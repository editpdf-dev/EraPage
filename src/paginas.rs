//! Organizar paginas: reordenar, girar, eliminar y unir PDF con lopdf.

use lopdf::{Dictionary, Document, Object, ObjectId};
use crate::trf;

/// Una pagina del PDF resultado.
#[derive(Clone, Debug, PartialEq)]
pub struct PaginaOrigen {
    /// Indice del documento de entrada: 0 = PDF principal, 1.. = PDF anadidos.
    pub documento: usize,
    /// Indice de pagina dentro de ese documento, desde 0.
    pub pagina: usize,
    /// Grados que se suman a la rotacion que ya tiene la pagina (multiplo de 90).
    pub rotacion: i32,
}

/// Numero de paginas de un PDF, leido con lopdf.
pub fn contar_paginas(bytes: &[u8]) -> Result<usize, String> {
    let doc = Document::load_mem(bytes).map_err(|e| trf!("No se pudo leer el PDF: {e}", "Could not read the PDF: {e}"))?;
    Ok(doc.get_pages().len())
}

/// Crea un PDF nuevo con las paginas pedidas, en ese orden.
/// `documentos` son los PDF de entrada; el resultado copia solo las paginas usadas.
pub fn componer(documentos: &[Vec<u8>], paginas: &[PaginaOrigen]) -> Result<Vec<u8>, String> {
    if paginas.is_empty() {
        return Err(trf!("El PDF debe tener al menos una página.", "The PDF must have at least one page."));
    }
    let mut salida = Document::with_version("1.5");
    let pages_id = salida.new_object_id();
    let catalog_id = salida.new_object_id();

    // Diccionarios base de cada pagina, ya con sus atributos heredados copiados.
    let mut bases: Vec<Vec<Dictionary>> = Vec::with_capacity(documentos.len());
    let mut max_id: u32 = 1;
    for (indice, bytes) in documentos.iter().enumerate() {
        let mut doc = Document::load_mem(bytes)
            .map_err(|e| trf!("No se pudo leer el PDF {}: {e}", "Could not read PDF {}: {e}", indice + 1))?;
        let ids: Vec<ObjectId> = doc.get_pages().into_values().collect();
        // Copia los atributos heredados (MediaBox, Resources, Rotate) a cada pagina
        // antes de renumerar, para que no apunten a objetos de otro documento.
        for page_id in ids {
            let pagina = materializar(&doc, page_id)
                .map_err(|e| trf!("No se pudo leer una página del PDF {}: {e}", "Could not read a page of PDF {}: {e}", indice + 1))?;
            doc.objects.insert(page_id, Object::Dictionary(pagina));
        }
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;
        // Los diccionarios se copian ya renumerados, para que Contents y Resources
        // apunten a los objetos nuevos de este documento.
        let mapas = doc.get_pages();
        let mut paginas_doc = Vec::with_capacity(mapas.len());
        for numero in 1..=mapas.len() as u32 {
            let page_id = *mapas
                .get(&numero)
                .ok_or_else(|| trf!("No se pudo leer una página del PDF {}: {numero}", "Could not read a page of PDF {}: {numero}", indice + 1))?;
            let copia = doc
                .get_dictionary(page_id)
                .map_err(|e| trf!("No se pudo leer una página del PDF {}: {e}", "Could not read a page of PDF {}: {e}", indice + 1))?
                .clone();
            paginas_doc.push(copia);
        }
        bases.push(paginas_doc);
        for (id, objeto) in doc.objects {
            salida.objects.insert(id, objeto);
        }
    }
    salida.max_id = max_id;

    let mut hijos = Vec::with_capacity(paginas.len());
    for pedida in paginas {
        let mut dict = bases
            .get(pedida.documento)
            .and_then(|lista| lista.get(pedida.pagina))
            .cloned()
            .ok_or_else(|| trf!("La página {} no existe en el PDF.", "Page {} does not exist in the PDF.", pedida.pagina + 1))?;
        // Cada pagina pedida se copia en un objeto nuevo: la misma pagina puede repetirse
        // con giros distintos.
        let id = salida.new_object_id();
        dict.set("Parent", Object::Reference(pages_id));
        let actual = dict
            .get(b"Rotate")
            .ok()
            .and_then(|o| o.as_i64().ok())
            .unwrap_or(0);
        let rotacion = (actual + pedida.rotacion as i64).rem_euclid(360);
        if rotacion == 0 {
            dict.remove(b"Rotate");
        } else {
            dict.set("Rotate", Object::Integer(rotacion));
        }
        salida.objects.insert(id, Object::Dictionary(dict));
        hijos.push(Object::Reference(id));
    }

    let mut pages = Dictionary::new();
    pages.set("Type", Object::Name(b"Pages".to_vec()));
    pages.set("Kids", Object::Array(hijos));
    pages.set("Count", Object::Integer(paginas.len() as i64));
    salida.objects.insert(pages_id, Object::Dictionary(pages));

    let mut catalog = Dictionary::new();
    catalog.set("Type", Object::Name(b"Catalog".to_vec()));
    catalog.set("Pages", Object::Reference(pages_id));
    salida.objects.insert(catalog_id, Object::Dictionary(catalog));
    salida.trailer.set("Root", catalog_id);

    // quita objetos huerfanos (paginas eliminadas, catalogos viejos) para no engordar el archivo
    salida.prune_objects();
    salida.renumber_objects();

    let mut bytes = Vec::new();
    salida
        .save_to(&mut bytes)
        .map_err(|e| trf!("No se pudo escribir el PDF: {e}", "Could not write the PDF: {e}"))?;
    Ok(bytes)
}

fn materializar(doc: &Document, page_id: ObjectId) -> lopdf::Result<Dictionary> {
    let mut pagina = doc.get_dictionary(page_id)?.clone();
    let media = atributo_heredado(doc, page_id, b"MediaBox")?
        .ok_or_else(|| lopdf::Error::DictKey("MediaBox".to_owned()))?;
    let crop = atributo_heredado(doc, page_id, b"CropBox")?.unwrap_or_else(|| media.clone());
    let recursos = atributo_heredado(doc, page_id, b"Resources")?
        .unwrap_or_else(|| Object::Dictionary(Dictionary::new()));
    let rotacion = atributo_heredado(doc, page_id, b"Rotate")?.unwrap_or(Object::Integer(0));
    pagina.set("MediaBox", media);
    pagina.set("CropBox", crop);
    pagina.set("Resources", recursos);
    pagina.set("Rotate", rotacion);
    Ok(pagina)
}

fn atributo_heredado(doc: &Document, page_id: ObjectId, clave: &[u8]) -> lopdf::Result<Option<Object>> {
    let mut actual = page_id;
    let mut visitados = std::collections::HashSet::new();
    loop {
        if !visitados.insert(actual) {
            return Err(lopdf::Error::ReferenceCycle(actual));
        }
        let nodo = doc.get_dictionary(actual)?;
        if let Ok(valor) = nodo.get(clave)
            && let Ok((_, objeto)) = doc.dereference(valor)
            && !matches!(objeto, Object::Null)
        {
            return Ok(Some(valor.clone()));
        }
        match nodo.get(b"Parent") {
            Ok(Object::Reference(padre)) => actual = *padre,
            _ => return Ok(None),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    use lopdf::dictionary;
    use lopdf::content::{Content, Operation};

    /// PDF con una pagina de tamano y texto dados.
    fn pdf_de_prueba(ancho: i64, alto: i64, texto: &str) -> Vec<u8> {
        let mut doc = Document::with_version("1.4");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
            "Encoding" => "WinAnsiEncoding",
        });
        let recursos = doc.add_object(dictionary! {
            "Font" => dictionary! { "F1" => font_id },
        });
        let contenido = Content {
            operations: vec![
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["F1".into(), 18.into()]),
                Operation::new("Td", vec![40.into(), (alto - 60).into()]),
                Operation::new("Tj", vec![Object::string_literal(texto)]),
                Operation::new("ET", vec![]),
            ],
        };
        let contenido_id = doc.add_object(lopdf::Stream::new(
            dictionary! {},
            contenido.encode().expect("contenido"),
        ));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => contenido_id,
            "Resources" => recursos,
            "MediaBox" => vec![0.into(), 0.into(), ancho.into(), alto.into()],
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page_id.into()],
                "Count" => 1,
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).expect("guardar");
        bytes
    }

    fn pag(doc: usize, pagina: usize, rot: i32) -> PaginaOrigen {
        PaginaOrigen {
            documento: doc,
            pagina,
            rotacion: rot,
        }
    }

    #[test]
    fn reordena_elimina_y_gira() {
        let a = pdf_de_prueba(200, 100, "Uno");
        let b = pdf_de_prueba(300, 150, "Dos");
        // Dos paginas, de dos documentos distintos: la primera es la "Dos", girada.
        let resultado = componer(
            &[a, b],
            &[pag(1, 0, 90), pag(0, 0, 0), pag(0, 0, 180)],
        )
        .expect("componer");
        let ruta = std::env::temp_dir().join("editpdf-prueba-organizar.pdf");
        std::fs::write(&ruta, &resultado).expect("escribir");
        let visor = crate::visor::Visor::abrir(&ruta).expect("abrir");
        assert_eq!(visor.paginas, 3);
        // "Dos" (300x150) girada 90 grados queda de 150x300.
        assert_eq!(visor.dimensiones(0).expect("dim 0"), (150.0, 300.0));
        assert_eq!(visor.dimensiones(1).expect("dim 1"), (200.0, 100.0));
        assert_eq!(visor.lineas_texto(0)[0].texto, "Dos");
        assert_eq!(visor.lineas_texto(1)[0].texto, "Uno");
        assert_eq!(visor.lineas_texto(2)[0].texto, "Uno");
        let _ = std::fs::remove_file(&ruta);
    }

    #[test]
    fn sin_paginas_da_error() {
        let a = pdf_de_prueba(200, 100, "Uno");
        assert!(componer(&[a], &[]).is_err());
        assert!(componer(&[pdf_de_prueba(100, 100, "x")], &[pag(0, 5, 0)]).is_err());
    }

    #[test]
    fn cuenta_paginas() {
        let a = pdf_de_prueba(200, 100, "Uno");
        assert_eq!(contar_paginas(&a).expect("contar"), 1);
        assert!(contar_paginas(b"no es un pdf").is_err());
    }
}
