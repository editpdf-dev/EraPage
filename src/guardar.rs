//! Escritura del PDF con los elementos editados usando lopdf.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use lopdf::{Dictionary, Document, Object, ObjectId, Stream};

use crate::edicion::{Contenido, Elemento, Fuente, Tapa};

pub fn exportar(original: &[u8], elementos: &[Elemento]) -> Result<Vec<u8>, String> {
    if elementos.is_empty() {
        return Ok(original.to_vec());
    }
    let mut doc = Document::load_mem(original)
        .map_err(|e| format!("No se pudo leer el PDF original: {e}"))?;
    let paginas = doc.get_pages();
    let mut fuentes: BTreeMap<(u8, bool), ObjectId> = BTreeMap::new();

    let mut por_pagina: BTreeMap<usize, Vec<&Elemento>> = BTreeMap::new();
    for el in elementos {
        por_pagina.entry(el.pagina).or_default().push(el);
    }

    for (indice, lista) in por_pagina {
        let numero = indice as u32 + 1;
        let page_id = *paginas
            .get(&numero)
            .ok_or_else(|| format!("La página {numero} no existe en el PDF."))?;

        let mut contenido: Vec<u8> = Vec::new();
        let mut fuentes_usadas: Vec<(u8, bool)> = Vec::new();
        let mut imagenes_usadas: Vec<(String, ObjectId)> = Vec::new();

        for el in lista {
            match &el.contenido {
                Contenido::Texto {
                    texto,
                    tamano,
                    color,
                    fuente,
                    negrita,
                    tapa,
                } => {
                    if let Some(t) = tapa {
                        escribir_tapa(&mut contenido, el.x + t.dx, el.y + t.dy, t);
                    }
                    if texto.trim().is_empty() {
                        continue;
                    }
                    let clave = (fuente.indice(), *negrita);
                    if !fuentes_usadas.contains(&clave) {
                        fuentes_usadas.push(clave);
                    }
                    let nombre = nombre_fuente(clave);
                    let tamano = tamano.clamp(1.0, 500.0);
                    let r = color[0] as f32 / 255.0;
                    let g = color[1] as f32 / 255.0;
                    let b = color[2] as f32 / 255.0;
                    for (i, linea) in texto.split('\n').enumerate() {
                        let y = el.y - i as f32 * tamano * 1.15;
                        contenido.extend_from_slice(
                            format!(
                                "BT /{nombre} {tamano:.2} Tf {r:.3} {g:.3} {b:.3} rg 1 0 0 1 {:.2} {y:.2} Tm (",
                                el.x
                            )
                            .as_bytes(),
                        );
                        escribir_texto(&mut contenido, linea);
                        contenido.extend_from_slice(b") Tj ET\n");
                    }
                }
                Contenido::Imagen {
                    imagen,
                    ancho,
                    alto,
                } => {
                    let ancho = ancho.max(1.0);
                    let alto = alto.max(1.0);
                    let nombre = format!("EPIm{}", imagenes_usadas.len() + 1);
                    let id = doc.add_object(stream_imagen(imagen.ancho_px, imagen.alto_px, &imagen.rgba));
                    contenido.extend_from_slice(
                        format!(
                            "q {ancho:.2} 0 0 {alto:.2} {:.2} {:.2} cm /{nombre} Do Q\n",
                            el.x, el.y
                        )
                        .as_bytes(),
                    );
                    imagenes_usadas.push((nombre, id));
                }
            }
        }
        if contenido.is_empty() {
            continue;
        }

        let contenido_id = doc.add_object(Stream::new(Dictionary::new(), contenido));

        // Recursos de la pagina: copia los heredados y anade fuentes e imagenes nuevas.
        let mut recursos = {
            let (directa, ids) = doc
                .get_page_resources(page_id)
                .map_err(|e| format!("No se pudieron leer los recursos de la página {numero}: {e}"))?;
            if let Some(d) = directa {
                d.clone()
            } else if let Some(id) = ids.first() {
                doc.get_dictionary(*id).cloned().unwrap_or_default()
            } else {
                Dictionary::new()
            }
        };

        if !fuentes_usadas.is_empty() {
            let mut fuentes_dict = subdiccionario(&doc, &recursos, b"Font");
            for clave in &fuentes_usadas {
                let obj_id = match fuentes.get(clave) {
                    Some(id) => *id,
                    None => {
                        let base = match clave.0 {
                            0 => Fuente::Sans,
                            1 => Fuente::Serif,
                            _ => Fuente::Mono,
                        }
                        .base_pdf(clave.1);
                        let id = doc.add_object(diccionario_fuente(base));
                        fuentes.insert(*clave, id);
                        id
                    }
                };
                fuentes_dict.set(nombre_fuente(*clave), Object::Reference(obj_id));
            }
            recursos.set("Font", Object::Dictionary(fuentes_dict));
        }

        if !imagenes_usadas.is_empty() {
            let mut xobjetos = subdiccionario(&doc, &recursos, b"XObject");
            for (nombre, id) in imagenes_usadas {
                xobjetos.set(nombre, Object::Reference(id));
            }
            recursos.set("XObject", Object::Dictionary(xobjetos));
        }

        let pagina = doc
            .get_dictionary_mut(page_id)
            .map_err(|e| format!("No se pudo modificar la página {numero}: {e}"))?;
        let nuevo_contenido = match pagina.get(b"Contents").ok() {
            Some(Object::Array(actual)) => {
                let mut lista = actual.clone();
                lista.push(Object::Reference(contenido_id));
                lista
            }
            Some(Object::Reference(r)) => {
                vec![Object::Reference(*r), Object::Reference(contenido_id)]
            }
            Some(otro) => vec![otro.clone(), Object::Reference(contenido_id)],
            None => vec![Object::Reference(contenido_id)],
        };
        pagina.set("Contents", Object::Array(nuevo_contenido));
        pagina.set("Resources", Object::Dictionary(recursos));
    }

    let mut salida = Vec::new();
    doc.save_to(&mut salida)
        .map_err(|e| format!("No se pudo escribir el PDF: {e}"))?;
    Ok(salida)
}

/// Ruta de la copia de respaldo: `<nombre>-respaldo.pdf` en la misma carpeta.
pub fn ruta_respaldo(ruta: &Path) -> PathBuf {
    let base = ruta
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "documento".to_owned());
    ruta.with_file_name(format!("{base}-respaldo.pdf"))
}

/// Sobrescribe `ruta` con `bytes` de forma segura: escribe primero un archivo
/// temporal en la misma carpeta y guarda una copia de respaldo del original.
/// Devuelve la ruta del respaldo.
pub fn escribir_con_respaldo(ruta: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
    let Some(carpeta) = ruta.parent() else {
        return Err("La ruta no tiene carpeta.".to_owned());
    };
    let nombre = ruta
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "documento.pdf".to_owned());
    let temporal = carpeta.join(format!(".{nombre}.tmp"));

    // 1. Escribe el contenido nuevo en el temporal.
    if let Err(e) = std::fs::write(&temporal, bytes) {
        return Err(format!("No se pudo escribir el archivo temporal: {e}"));
    }
    // 2. Copia el original al respaldo; si falla, el original queda intacto.
    let respaldo = ruta_respaldo(ruta);
    if let Err(e) = std::fs::copy(ruta, &respaldo) {
        let _ = std::fs::remove_file(&temporal);
        return Err(format!("No se pudo crear la copia de respaldo: {e}"));
    }
    // 3. Reemplaza el original con el temporal.
    if let Err(e) = std::fs::rename(&temporal, ruta) {
        let _ = std::fs::remove_file(&temporal);
        return Err(format!("No se pudo reemplazar el PDF: {e}"));
    }
    Ok(respaldo)
}

fn nombre_fuente(clave: (u8, bool)) -> &'static str {
    match (clave.0, clave.1) {
        (0, false) => "EPF1",
        (0, true) => "EPF2",
        (1, false) => "EPF3",
        (1, true) => "EPF4",
        (2, false) => "EPF5",
        _ => "EPF6",
    }
}

fn diccionario_fuente(base: &str) -> Dictionary {
    let mut dict = Dictionary::new();
    dict.set("Type", Object::Name(b"Font".to_vec()));
    dict.set("Subtype", Object::Name(b"Type1".to_vec()));
    dict.set("BaseFont", Object::Name(base.as_bytes().to_vec()));
    dict.set("Encoding", Object::Name(b"WinAnsiEncoding".to_vec()));
    dict
}

pub(crate) fn stream_imagen(ancho_px: u32, alto_px: u32, rgba: &[u8]) -> Stream {
    let mut rgb = Vec::with_capacity((ancho_px as usize) * (alto_px as usize) * 3);
    for px in rgba.as_chunks::<4>().0 {
        let alfa = px[3] as u32;
        let fondo = 255u32 * (255 - alfa);
        let mezclar = |c: u8| ((c as u32 * alfa + fondo) / 255) as u8;
        rgb.push(mezclar(px[0]));
        rgb.push(mezclar(px[1]));
        rgb.push(mezclar(px[2]));
    }
    let mut dict = Dictionary::new();
    dict.set("Type", Object::Name(b"XObject".to_vec()));
    dict.set("Subtype", Object::Name(b"Image".to_vec()));
    dict.set("Width", Object::Integer(ancho_px as i64));
    dict.set("Height", Object::Integer(alto_px as i64));
    dict.set("ColorSpace", Object::Name(b"DeviceRGB".to_vec()));
    dict.set("BitsPerComponent", Object::Integer(8));
    let mut stream = Stream::new(dict, rgb);
    let _ = stream.compress();
    stream
}

fn subdiccionario(doc: &Document, recursos: &Dictionary, clave: &[u8]) -> Dictionary {
    match recursos.get(clave).ok() {
        Some(Object::Dictionary(d)) => d.clone(),
        Some(Object::Reference(id)) => doc.get_dictionary(*id).cloned().unwrap_or_default(),
        _ => Dictionary::new(),
    }
}

fn escribir_tapa(salida: &mut Vec<u8>, x: f32, y: f32, tapa: &Tapa) {
    let r = tapa.color[0] as f32 / 255.0;
    let g = tapa.color[1] as f32 / 255.0;
    let b = tapa.color[2] as f32 / 255.0;
    salida.extend_from_slice(
        format!(
            "{r:.3} {g:.3} {b:.3} rg {x:.2} {y:.2} {:.2} {:.2} re f\n",
            tapa.ancho.max(0.1),
            tapa.alto.max(0.1)
        )
        .as_bytes(),
    );
}

/// Caracter a byte en WinAnsi (CP1252). Lo que no se puede escribir queda como '?'.
fn winansi(c: char) -> u8 {
    match c {
        '€' => 0x80,
        '‚' => 0x82,
        'ƒ' => 0x83,
        '„' => 0x84,
        '…' => 0x85,
        '†' => 0x86,
        '‡' => 0x87,
        'ˆ' => 0x88,
        '‰' => 0x89,
        'Š' => 0x8A,
        '‹' => 0x8B,
        'Œ' => 0x8C,
        'Ž' => 0x8E,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '•' => 0x95,
        '–' => 0x96,
        '—' => 0x97,
        '˜' => 0x98,
        '™' => 0x99,
        'š' => 0x9A,
        '›' => 0x9B,
        'œ' => 0x9C,
        'ž' => 0x9E,
        'Ÿ' => 0x9F,
        c if (c as u32) >= 0x20 && (c as u32) <= 0xFF => c as u8,
        _ => b'?',
    }
}

/// Escribe una cadena como literal PDF escapado.
fn escribir_texto(salida: &mut Vec<u8>, texto: &str) {
    for c in texto.chars() {
        let byte = winansi(c);
        match byte {
            b'\\' | b'(' | b')' => {
                salida.push(b'\\');
                salida.push(byte);
            }
            b if b < 0x20 || b == 0x7F => salida.push(b'?'),
            b => salida.push(b),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::edicion::{Imagen, Tapa};
    use crate::visor::Visor;

    fn pdf_de_prueba() -> Vec<u8> {
        let contenido = "0 0 1 rg 10 10 100 50 re f\n";
        let objetos = [
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_owned(),
            "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_owned(),
            "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 4 0 R >>\nendobj\n".to_owned(),
            format!(
                "4 0 obj\n<< /Length {} >>\nstream\n{contenido}endstream\nendobj\n",
                contenido.len()
            ),
        ];
        let mut pdf = b"%PDF-1.4\n".to_vec();
        let mut posiciones = Vec::new();
        for objeto in &objetos {
            posiciones.push(pdf.len());
            pdf.extend_from_slice(objeto.as_bytes());
        }
        let inicio_xref = pdf.len();
        pdf.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", posiciones.len() + 1).as_bytes(),
        );
        for pos in &posiciones {
            pdf.extend_from_slice(format!("{pos:010} 00000 n \n").as_bytes());
        }
        pdf.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{inicio_xref}\n%%EOF\n",
                posiciones.len() + 1
            )
            .as_bytes(),
        );
        pdf
    }

    #[test]
    fn exporta_texto_tapa_e_imagen() {
        let ctx = eframe::egui::Context::default();
        let imagen = Imagen::desde_rgba(&ctx, 2, 2, vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255], "prueba");
        let elementos = vec![
            Elemento {
                id: 1,
                pagina: 0,
                x: 30.0,
                y: 120.0,
                contenido: Contenido::Texto {
                    texto: "Hola (mundo) ñ".to_owned(),
                    tamano: 14.0,
                    color: [0, 0, 0],
                    fuente: Fuente::Sans,
                    negrita: true,
                    tapa: Some(Tapa {
                        dx: -2.0,
                        dy: -3.0,
                        ancho: 120.0,
                        alto: 20.0,
                        color: [255, 255, 255],
                    }),
                },
            },
            Elemento {
                id: 2,
                pagina: 0,
                x: 40.0,
                y: 20.0,
                contenido: Contenido::Imagen {
                    imagen,
                    ancho: 30.0,
                    alto: 30.0,
                },
            },
        ];

        let base = pdf_de_prueba();
        let salida = exportar(&base, &elementos).expect("exportar");
        assert!(salida.len() > base.len());
        assert!(salida.starts_with(b"%PDF-"));

        let ruta = std::env::temp_dir().join("editpdf-prueba-exportado.pdf");
        std::fs::write(&ruta, &salida).expect("escribir");
        let visor = Visor::abrir(&ruta).expect("el PDF exportado debe abrir");
        assert_eq!(visor.paginas, 1);
        assert_eq!(visor.dimensiones(0).expect("dimensiones"), (300.0, 200.0));
        let lineas = visor.lineas_texto(0);
        assert!(
            lineas.iter().any(|l| l.texto.contains("Hola")),
            "el texto nuevo debe estar en el PDF: {lineas:?}"
        );
        let _ = std::fs::remove_file(&ruta);
    }

    #[test]
    fn guardar_crea_respaldo_y_reemplaza_con_temporal() {
        let dir = std::env::temp_dir().join("editpdf-prueba-guardar");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("carpeta");
        let ruta = dir.join("documento.pdf");
        std::fs::write(&ruta, b"original").expect("original");

        let respaldo = escribir_con_respaldo(&ruta, b"nuevo").expect("guardar");
        assert_eq!(respaldo, dir.join("documento-respaldo.pdf"));
        assert_eq!(std::fs::read(&ruta).expect("leer"), b"nuevo");
        assert_eq!(std::fs::read(&respaldo).expect("leer respaldo"), b"original");
        assert!(
            !dir.join(".documento.pdf.tmp").exists(),
            "el temporal debe desaparecer"
        );

        // Al guardar otra vez, el respaldo contiene la version anterior.
        escribir_con_respaldo(&ruta, b"tercero").expect("segundo guardado");
        assert_eq!(std::fs::read(&ruta).expect("leer"), b"tercero");
        assert_eq!(
            std::fs::read(&respaldo).expect("leer respaldo"),
            b"nuevo"
        );

        // Si el original no existe, no se deja temporal ni archivo nuevo.
        let faltante = dir.join("no-existe.pdf");
        assert!(escribir_con_respaldo(&faltante, b"x").is_err());
        assert!(!faltante.exists());
        assert!(!dir.join(".no-existe.pdf.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sin_elementos_devuelve_el_original() {
        let base = pdf_de_prueba();
        let salida = exportar(&base, &[]).expect("exportar");
        assert_eq!(salida, base);
    }

    #[test]
    fn texto_escapa_parentesis_y_winansi() {
        let mut salida = Vec::new();
        escribir_texto(&mut salida, "a(b)c\\d\náé€");
        let mut esperado = b"a\\(b\\)c\\\\d?".to_vec();
        esperado.extend_from_slice(&[0xE1, 0xE9, 0x80]);
        assert_eq!(salida, esperado);
    }
}
