//! Escritura del PDF con los elementos editados usando lopdf.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use lopdf::{Dictionary, Document, Object, ObjectId, Stream};

use crate::edicion::{Contenido, Elemento, Fuente, Tapa};
use crate::paginas;
use crate::{tr, trf};

pub fn exportar(original: &[u8], elementos: &[Elemento]) -> Result<Vec<u8>, String> {
    if elementos.is_empty() {
        return Ok(original.to_vec());
    }
    let mut doc = Document::load_mem(original)
        .map_err(|e| trf!("No se pudo leer el PDF original: {e}", "Could not read the original PDF: {e}"))?;
    let paginas = doc.get_pages();
    let mut fuentes: BTreeMap<ClaveFuente, ObjectId> = BTreeMap::new();

    // 1. Glifos usados de cada fuente del dispositivo, para incrustarla en el PDF.
    let mut glifos: BTreeMap<u32, BTreeMap<u16, char>> = BTreeMap::new();
    for el in elementos {
        if let Contenido::Texto {
            texto,
            fuente: Fuente::Dispositivo(indice),
            ..
        } = &el.contenido
        {
            let datos = crate::fuentes::datos(*indice)?;
            let cara = abrir_cara(&datos)?;
            let usos = glifos.entry(*indice).or_default();
            for c in texto.chars().filter(|c| !matches!(c, '\n' | '\r')) {
                usos.entry(glifo(&cara, c)).or_insert(c);
            }
        }
    }
    let mut nombres_dispositivo: BTreeMap<ClaveFuente, String> = BTreeMap::new();
    for (n, (indice, usos)) in glifos.iter().enumerate() {
        let (id, nombre) = fuente_dispositivo(&mut doc, n + 1, *indice, usos)?;
        fuentes.insert(ClaveFuente::Dispositivo(*indice), id);
        nombres_dispositivo.insert(ClaveFuente::Dispositivo(*indice), nombre);
    }

    let mut por_pagina: BTreeMap<usize, Vec<&Elemento>> = BTreeMap::new();
    for el in elementos {
        por_pagina.entry(el.pagina).or_default().push(el);
    }

    for (indice, lista) in por_pagina {
        let numero = indice as u32 + 1;
        let page_id = *paginas
            .get(&numero)
            .ok_or_else(|| trf!("La página {numero} no existe en el PDF.", "Page {numero} does not exist in the PDF."))?;

        let mut contenido: Vec<u8> = Vec::new();
        let mut fuentes_usadas: Vec<ClaveFuente> = Vec::new();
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
                    let clave = match fuente {
                        Fuente::Dispositivo(i) => ClaveFuente::Dispositivo(*i),
                        Fuente::Sans => ClaveFuente::Estandar(0, *negrita),
                        Fuente::Serif => ClaveFuente::Estandar(1, *negrita),
                        Fuente::Mono => ClaveFuente::Estandar(2, *negrita),
                    };
                    if !fuentes_usadas.contains(&clave) {
                        fuentes_usadas.push(clave);
                    }
                    let nombre = nombre_de_fuente(clave, &nombres_dispositivo);
                    let tamano = tamano.clamp(1.0, 500.0);
                    let r = color[0] as f32 / 255.0;
                    let g = color[1] as f32 / 255.0;
                    let b = color[2] as f32 / 255.0;
                    for (i, linea) in crate::edicion::lineas_de_texto(texto).into_iter().enumerate() {
                        let y = el.y - i as f32 * tamano * 1.15;
                        contenido.extend_from_slice(
                            format!(
                                "BT /{nombre} {tamano:.2} Tf {r:.3} {g:.3} {b:.3} rg 1 0 0 1 {:.2} {y:.2} Tm ",
                                el.x
                            )
                            .as_bytes(),
                        );
                        match fuente {
                            Fuente::Dispositivo(indice) => {
                                escribir_texto_dispositivo(&mut contenido, linea, *indice)?;
                            }
                            _ => {
                                contenido.push(b'(');
                                escribir_texto(&mut contenido, linea);
                                contenido.push(b')');
                            }
                        }
                        contenido.extend_from_slice(b" Tj ET\n");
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
        // En paginas giradas, los elementos se guardan en coordenadas visibles:
        // se pasan a las coordenadas sin girar del contenido con una matriz.
        let (ancho_pagina, alto_pagina, rotacion) = paginas::tamano_y_rotacion_pagina(&doc, page_id)
            .map_err(|e| {
                trf!(
                    "No se pudieron leer las medidas de la página {numero}: {e}",
                    "Could not read the measurements of page {numero}: {e}"
                )
            })?;
        if rotacion != 0 {
            let mut con_giro = Vec::with_capacity(contenido.len() + 64);
            match rotacion {
                90 => con_giro.extend_from_slice(
                    format!("q 0 1 -1 0 {ancho_pagina:.2} 0 cm\n").as_bytes(),
                ),
                180 => con_giro.extend_from_slice(
                    format!("q -1 0 0 -1 {ancho_pagina:.2} {alto_pagina:.2} cm\n").as_bytes(),
                ),
                _ => con_giro.extend_from_slice(
                    format!("q 0 -1 1 0 0 {alto_pagina:.2} cm\n").as_bytes(),
                ),
            }
            con_giro.extend_from_slice(&contenido);
            con_giro.extend_from_slice(b"Q\n");
            contenido = con_giro;
        }

        let contenido_id = doc.add_object(Stream::new(Dictionary::new(), contenido));

        // Recursos de la pagina: copia los heredados y anade fuentes e imagenes nuevas.
        let mut recursos = {
            let (directa, ids) = doc
                .get_page_resources(page_id)
                .map_err(|e| trf!("No se pudieron leer los recursos de la página {numero}: {e}", "Could not read the resources of page {numero}: {e}"))?;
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
                        let (indice, negrita) = match clave {
                            ClaveFuente::Estandar(i, n) => (*i, *n),
                            ClaveFuente::Dispositivo(_) => {
                                return Err(trf!("Falta incrustar una fuente del dispositivo.", "A device font is not embedded."));
                            }
                        };
                        let base = match indice {
                            0 => Fuente::Sans,
                            1 => Fuente::Serif,
                            _ => Fuente::Mono,
                        }
                        .base_pdf(negrita);
                        let id = doc.add_object(diccionario_fuente(base));
                        fuentes.insert(*clave, id);
                        id
                    }
                };
                fuentes_dict.set(
                    nombre_de_fuente(*clave, &nombres_dispositivo),
                    Object::Reference(obj_id),
                );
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

        // Si /Contents es una referencia a un arreglo, se copian sus elementos.
        let actual = doc
            .get_dictionary(page_id)
            .map_err(|e| trf!("No se pudo modificar la página {numero}: {e}", "Could not modify page {numero}: {e}"))?
            .get(b"Contents")
            .ok()
            .cloned();
        let nuevo_contenido = match actual {
            Some(Object::Array(actual)) => {
                let mut lista = actual;
                lista.push(Object::Reference(contenido_id));
                lista
            }
            Some(Object::Reference(r)) => match doc.get_object(r) {
                Ok(Object::Array(actual)) => {
                    let mut lista = actual.clone();
                    lista.push(Object::Reference(contenido_id));
                    lista
                }
                _ => vec![Object::Reference(r), Object::Reference(contenido_id)],
            },
            Some(otro) => vec![otro, Object::Reference(contenido_id)],
            None => vec![Object::Reference(contenido_id)],
        };
        let pagina = doc
            .get_dictionary_mut(page_id)
            .map_err(|e| trf!("No se pudo modificar la página {numero}: {e}", "Could not modify page {numero}: {e}"))?;
        pagina.set("Contents", Object::Array(nuevo_contenido));
        pagina.set("Resources", Object::Dictionary(recursos));
    }

    let mut salida = Vec::new();
    doc.save_to(&mut salida)
        .map_err(|e| trf!("No se pudo escribir el PDF: {e}", "Could not write the PDF: {e}"))?;
    Ok(salida)
}

/// Ruta de la copia de respaldo: `<nombre>-respaldo.pdf` en la misma carpeta.
pub fn ruta_respaldo(ruta: &Path) -> PathBuf {
    let base = ruta
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| tr!("documento", "document").to_owned());
    ruta.with_file_name(trf!("{base}-respaldo.pdf", "{base}-backup.pdf"))
}

/// Sobrescribe `ruta` con `bytes` de forma segura: escribe primero un archivo
/// temporal en la misma carpeta y guarda una copia de respaldo del original.
/// Devuelve la ruta del respaldo.
pub fn escribir_con_respaldo(ruta: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
    let Some(carpeta) = ruta.parent() else {
        return Err(trf!("La ruta no tiene carpeta.", "The path has no folder."));
    };
    let nombre = ruta
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| tr!("documento.pdf", "document.pdf").to_owned());
    let temporal = carpeta.join(format!(".{nombre}.tmp"));

    // 1. Escribe el contenido nuevo en el temporal.
    if let Err(e) = std::fs::write(&temporal, bytes) {
        return Err(trf!("No se pudo escribir el archivo temporal: {e}", "Could not write the temporary file: {e}"));
    }
    // 2. Copia el original al respaldo; si falla, el original queda intacto.
    let respaldo = ruta_respaldo(ruta);
    if let Err(e) = std::fs::copy(ruta, &respaldo) {
        let _ = std::fs::remove_file(&temporal);
        return Err(trf!("No se pudo crear la copia de respaldo: {e}", "Could not create the backup copy: {e}"));
    }
    // 3. Reemplaza el original con el temporal.
    if let Err(e) = std::fs::rename(&temporal, ruta) {
        let _ = std::fs::remove_file(&temporal);
        return Err(trf!("No se pudo reemplazar el PDF: {e}", "Could not replace the PDF: {e}"));
    }
    Ok(respaldo)
}

/// Fuente usada por un texto: una de las estandar del PDF o una del dispositivo.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum ClaveFuente {
    Estandar(u8, bool),
    Dispositivo(u32),
}

/// Nombre del recurso de fuente dentro de la pagina.
fn nombre_de_fuente(
    clave: ClaveFuente,
    dispositivo: &BTreeMap<ClaveFuente, String>,
) -> String {
    match clave {
        ClaveFuente::Estandar(indice, negrita) => match (indice, negrita) {
            (0, false) => "EPF1".to_owned(),
            (0, true) => "EPF2".to_owned(),
            (1, false) => "EPF3".to_owned(),
            (1, true) => "EPF4".to_owned(),
            (2, false) => "EPF5".to_owned(),
            _ => "EPF6".to_owned(),
        },
        ClaveFuente::Dispositivo(_) => dispositivo
            .get(&clave)
            .cloned()
            .unwrap_or_else(|| "EPD1".to_owned()),
    }
}

/// Numero de glifo de un caracter. Si la fuente no lo tiene, usa '?' o el glifo 0.
fn glifo(cara: &ttf_parser::Face<'_>, c: char) -> u16 {
    cara.glyph_index(c)
        .map(|g| g.0)
        .unwrap_or_else(|| cara.glyph_index('?').map(|g| g.0).unwrap_or(0))
}

/// Lee la fuente del dispositivo como TrueType.
fn abrir_cara(datos: &[u8]) -> Result<ttf_parser::Face<'_>, String> {
    ttf_parser::Face::parse(datos, 0)
        .map_err(|_| trf!("No se pudo leer la fuente del dispositivo para guardar el PDF.", "Could not read the device font to save the PDF."))
}

/// Escribe una cadena con los numeros de glifo (Identity-H) de una fuente del dispositivo.
fn escribir_texto_dispositivo(
    salida: &mut Vec<u8>,
    texto: &str,
    indice: u32,
) -> Result<(), String> {
    let datos = crate::fuentes::datos(indice)?;
    let cara = abrir_cara(&datos)?;
    salida.push(b'<');
    for c in texto.chars() {
        salida.extend_from_slice(format!("{:04X}", glifo(&cara, c)).as_bytes());
    }
    salida.push(b'>');
    Ok(())
}

/// Crea la fuente incrustada (Type0 / CIDFontType2) con el archivo TrueType,
/// sus anchos y el mapa ToUnicode de los glifos usados.
fn fuente_dispositivo(
    doc: &mut Document,
    numero: usize,
    indice: u32,
    usos: &BTreeMap<u16, char>,
) -> Result<(ObjectId, String), String> {
    let datos = crate::fuentes::datos(indice)?;
    let cara = abrir_cara(&datos)?;
    let escala = 1000.0 / f32::from(cara.units_per_em().max(1));
    // Nombre PostScript de la fuente (registro 6 de la tabla de nombres).
    let mut post = String::new();
    for nombre in cara.names() {
        if nombre.name_id == 6
            && let Some(texto) = nombre.to_string()
        {
            post = texto;
            if nombre.platform_id == ttf_parser::PlatformId::Windows {
                break;
            }
        }
    }
    let post: String = post
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let post = if post.is_empty() {
        format!("Fuente{numero}")
    } else {
        post
    };
    let base = format!("EPD{numero}+{post}");
    let nombre_recurso = format!("EPD{numero}");

    // Archivo de la fuente (TrueType).
    let mut cabecera = Dictionary::new();
    cabecera.set("Length1", Object::Integer(datos.len() as i64));
    let mut archivo = Stream::new(cabecera, datos.as_ref().clone());
    let _ = archivo.compress();
    let archivo_id = doc.add_object(archivo);

    // Descriptor con las medidas de la fuente.
    let bbox = cara.global_bounding_box();
    let en_mil = |v: i16| f64::from(f32::from(v) * escala);
    let ascenso = f32::from(cara.ascender()) * escala;
    let descenso = f32::from(cara.descender()) * escala;
    let altura = cara
        .capital_height()
        .map(|v| f32::from(v) * escala)
        .unwrap_or(ascenso * 0.7);
    let mut descriptor = Dictionary::new();
    descriptor.set("Type", Object::Name(b"FontDescriptor".to_vec()));
    descriptor.set("FontName", Object::Name(base.as_bytes().to_vec()));
    descriptor.set("Flags", Object::Integer(32));
    descriptor.set(
        "FontBBox",
        Object::Array(vec![
            Object::Real(en_mil(bbox.x_min)),
            Object::Real(en_mil(bbox.y_min)),
            Object::Real(en_mil(bbox.x_max)),
            Object::Real(en_mil(bbox.y_max)),
        ]),
    );
    descriptor.set("ItalicAngle", Object::Integer(0));
    descriptor.set("Ascent", Object::Integer(ascenso.round() as i64));
    descriptor.set("Descent", Object::Integer(descenso.round() as i64));
    descriptor.set("CapHeight", Object::Integer(altura.round() as i64));
    descriptor.set("StemV", Object::Integer(80));
    descriptor.set("FontFile2", Object::Reference(archivo_id));
    let descriptor_id = doc.add_object(descriptor);

    // Ancho de cada glifo usado.
    let mut anchos: Vec<Object> = Vec::new();
    for gid in usos.keys() {
        let ancho = cara
            .glyph_hor_advance(ttf_parser::GlyphId(*gid))
            .map(|a| (f32::from(a) * escala).round() as i64)
            .unwrap_or(1000);
        anchos.push(Object::Integer(i64::from(*gid)));
        anchos.push(Object::Array(vec![Object::Integer(ancho)]));
    }
    let mut info = Dictionary::new();
    info.set("Registry", Object::string_literal("Adobe"));
    info.set("Ordering", Object::string_literal("Identity"));
    info.set("Supplement", Object::Integer(0));
    let mut cid = Dictionary::new();
    cid.set("Type", Object::Name(b"Font".to_vec()));
    cid.set("Subtype", Object::Name(b"CIDFontType2".to_vec()));
    cid.set("BaseFont", Object::Name(base.as_bytes().to_vec()));
    cid.set("CIDSystemInfo", Object::Dictionary(info));
    cid.set("FontDescriptor", Object::Reference(descriptor_id));
    cid.set("DW", Object::Integer(1000));
    cid.set("W", Object::Array(anchos));
    cid.set("CIDToGIDMap", Object::Name(b"Identity".to_vec()));
    let cid_id = doc.add_object(cid);

    // Mapa de glifos a caracteres para copiar y buscar el texto.
    let mapa = mapa_unicode(usos);
    let mut mapa_stream = Stream::new(Dictionary::new(), mapa.into_bytes());
    let _ = mapa_stream.compress();
    let mapa_id = doc.add_object(mapa_stream);

    // Fuente Type0 con codificacion Identity-H: los codigos son numeros de glifo.
    let mut fuente = Dictionary::new();
    fuente.set("Type", Object::Name(b"Font".to_vec()));
    fuente.set("Subtype", Object::Name(b"Type0".to_vec()));
    fuente.set("BaseFont", Object::Name(base.as_bytes().to_vec()));
    fuente.set("Encoding", Object::Name(b"Identity-H".to_vec()));
    fuente.set("DescendantFonts", Object::Array(vec![Object::Reference(cid_id)]));
    fuente.set("ToUnicode", Object::Reference(mapa_id));
    let id = doc.add_object(fuente);
    Ok((id, nombre_recurso))
}

/// Mapa ToUnicode (CMap) que relaciona cada numero de glifo con su caracter.
fn mapa_unicode(usos: &BTreeMap<u16, char>) -> String {
    let mut salida = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    let entradas: Vec<(&u16, &char)> = usos.iter().collect();
    for bloque in entradas.chunks(100) {
        salida.push_str(&format!("{} beginbfchar\n", bloque.len()));
        for (gid, c) in bloque {
            let mut utf16 = [0u16; 2];
            let codificados = c.encode_utf16(&mut utf16);
            let hex: String = codificados.iter().map(|u| format!("{u:04X}")).collect();
            salida.push_str(&format!("<{gid:04X}> <{hex}>\n"));
        }
        salida.push_str("endbfchar\n");
    }
    salida.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    salida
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
    fn exporta_fuente_del_dispositivo_incrustada() {
        let indice = crate::fuentes::de_prueba(
            "Prueba",
            include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf").to_vec(),
        );
        let elementos = vec![Elemento {
            id: 1,
            pagina: 0,
            x: 30.0,
            y: 120.0,
            contenido: Contenido::Texto {
                texto: "Hola niña".to_owned(),
                tamano: 14.0,
                color: [0, 0, 0],
                fuente: Fuente::Dispositivo(indice),
                negrita: false,
                tapa: None,
            },
        }];
        let base = pdf_de_prueba();
        let salida = exportar(&base, &elementos).expect("exportar con fuente del dispositivo");
        assert!(
            salida.len() > base.len() + 20_000,
            "el PDF debe incluir el archivo de la fuente"
        );
        let ruta = std::env::temp_dir().join(format!("editpdf-prueba-fuente-{indice}.pdf"));
        std::fs::write(&ruta, &salida).expect("escribir");
        let visor = Visor::abrir(&ruta).expect("el PDF exportado debe abrir");
        let lineas = visor.lineas_texto(0);
        assert!(
            lineas.iter().any(|l| l.texto.contains("Hola")),
            "el texto con la fuente incrustada debe leerse: {lineas:?}"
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
    fn texto_con_saltos_de_linea_de_windows_se_guarda_sin_interrogantes() {
        let elementos = vec![Elemento {
            id: 1,
            pagina: 0,
            x: 30.0,
            y: 120.0,
            contenido: Contenido::Texto {
                texto: "Hola\r\nmundo".to_owned(),
                tamano: 14.0,
                color: [0, 0, 0],
                fuente: Fuente::Sans,
                negrita: false,
                tapa: None,
            },
        }];
        let salida = exportar(&pdf_de_prueba(), &elementos).expect("exportar");
        let ruta = std::env::temp_dir().join("editpdf-prueba-crlf.pdf");
        std::fs::write(&ruta, &salida).expect("escribir");
        let visor = Visor::abrir(&ruta).expect("abrir");
        let lineas = visor.lineas_texto(0);
        assert!(lineas.iter().any(|l| l.texto == "Hola"), "{lineas:?}");
        assert!(lineas.iter().any(|l| l.texto == "mundo"), "{lineas:?}");
        assert!(
            lineas.iter().all(|l| !l.texto.contains('?')),
            "el retorno de carro no debe salir como ?: {lineas:?}"
        );
        let _ = std::fs::remove_file(&ruta);
    }

    #[test]
    fn conserva_el_contenido_en_un_arreglo_indirecto() {
        use lopdf::dictionary;
        let mut doc = Document::with_version("1.4");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding",
        });
        let contenido = "BT /F1 12 Tf 30 150 Td (Original) Tj ET\n";
        let stream_id = doc.add_object(Stream::new(Dictionary::new(), contenido.as_bytes().to_vec()));
        let array_id = doc.add_object(Object::Array(vec![Object::Reference(stream_id)]));
        let recursos_id = doc.add_object(dictionary! { "Font" => dictionary! { "F1" => font_id } });
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "Contents" => Object::Reference(array_id),
            "Resources" => recursos_id, "MediaBox" => vec![0.into(), 0.into(), 300.into(), 200.into()],
        });
        doc.objects.insert(pages_id, Object::Dictionary(dictionary! {
            "Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1,
        }));
        let catalog_id = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", catalog_id);
        let mut base = Vec::new();
        doc.save_to(&mut base).expect("guardar");

        let elementos = vec![Elemento {
            id: 1,
            pagina: 0,
            x: 30.0,
            y: 100.0,
            contenido: Contenido::Texto {
                texto: "Nuevo".to_owned(),
                tamano: 12.0,
                color: [0, 0, 0],
                fuente: Fuente::Sans,
                negrita: false,
                tapa: None,
            },
        }];
        let salida = exportar(&base, &elementos).expect("exportar");
        let ruta = std::env::temp_dir().join("editpdf-prueba-contenido-indirecto.pdf");
        std::fs::write(&ruta, &salida).expect("escribir");
        let visor = Visor::abrir(&ruta).expect("abrir");
        let lineas = visor.lineas_texto(0);
        assert!(lineas.iter().any(|l| l.texto == "Original"), "{lineas:?}");
        assert!(lineas.iter().any(|l| l.texto == "Nuevo"), "{lineas:?}");
        let doc = Document::load_mem(&salida).expect("leer");
        let pagina = doc
            .get_dictionary(*doc.get_pages().get(&1).expect("pagina"))
            .expect("pagina");
        let contenidos = pagina
            .get(b"Contents")
            .expect("Contents")
            .as_array()
            .expect("arreglo");
        assert!(
            contenidos.iter().all(|o| o.as_reference().is_ok()),
            "Contents no debe tener arreglos anidados: {contenidos:?}"
        );
        let _ = std::fs::remove_file(&ruta);
    }

    #[test]
    fn exporta_en_pagina_girada_en_su_posicion_visible() {
        use lopdf::dictionary;
        let mut doc = Document::with_version("1.4");
        let pages_id = doc.new_object_id();
        let contenido_id = doc.add_object(Stream::new(Dictionary::new(), b"".to_vec()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "Contents" => contenido_id,
            "MediaBox" => vec![0.into(), 0.into(), 300.into(), 200.into()],
            "Rotate" => Object::Integer(90),
        });
        doc.objects.insert(pages_id, Object::Dictionary(dictionary! {
            "Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1,
        }));
        let catalog_id = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", catalog_id);
        let mut base = Vec::new();
        doc.save_to(&mut base).expect("guardar");

        let elementos = vec![Elemento {
            id: 1,
            pagina: 0,
            x: 40.0,
            y: 200.0,
            contenido: Contenido::Texto {
                texto: "Nuevo".to_owned(),
                tamano: 12.0,
                color: [0, 0, 0],
                fuente: Fuente::Sans,
                negrita: false,
                tapa: None,
            },
        }];
        let salida = exportar(&base, &elementos).expect("exportar");
        let ruta = std::env::temp_dir().join("editpdf-prueba-girada-exportada.pdf");
        std::fs::write(&ruta, &salida).expect("escribir");
        let visor = Visor::abrir(&ruta).expect("abrir");
        assert_eq!(visor.dimensiones(0).expect("dims"), (200.0, 300.0));
        let lineas = visor.lineas_texto(0);
        assert_eq!(lineas.len(), 1, "{lineas:?}");
        let l = &lineas[0];
        assert_eq!(l.texto, "Nuevo");
        assert!((l.x - 40.0).abs() < 2.0, "x inesperada: {}", l.x);
        assert!((l.y - 200.0).abs() < 3.0, "y inesperada: {}", l.y);
        assert!(l.ancho > l.alto, "el texto debe verse horizontal: {l:?}");
        let _ = std::fs::remove_file(&ruta);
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
