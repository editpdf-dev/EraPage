"""Genera latest.json para la release de EraPage.

El campo `signature` debe ser el CONTENIDO del archivo .sig tal cual lo escribe
cargo-packager (texto base64). cargo-packager-updater lo decodifica una sola vez
al verificar la actualizacion. No hay que volver a codificarlo en base64.

Uso:
    python scripts/generar_latest.py --version 1.2.0 --notas "Texto" ^
        --url https://github.com/editpdf-dev/EraPage/releases/download/v1.2.0/editpdf_1.2.0_x64-setup.exe ^
        --sig dist/editpdf_1.2.0_x64-setup.exe.sig --salida dist/latest.json
"""

import argparse
import base64
import json
import sys
from datetime import datetime, timezone
from pathlib import Path


def firma_correcta(ruta_sig: Path) -> str:
    firma = ruta_sig.read_text(encoding="utf-8").strip()
    try:
        decodificada = base64.b64decode(firma, validate=True)
    except Exception as error:
        sys.exit(f"El .sig no es base64 valido: {error}")
    if not decodificada.startswith(b"untrusted comment:"):
        sys.exit(
            "El .sig no parece el archivo original de cargo-packager "
            "(al decodificarlo debe empezar por 'untrusted comment:'). "
            "No lo codifiques en base64 otra vez."
        )
    return firma


def main() -> None:
    parser = argparse.ArgumentParser(description="Genera latest.json de EraPage.")
    parser.add_argument("--version", required=True)
    parser.add_argument("--notas", required=True)
    parser.add_argument("--url", required=True)
    parser.add_argument("--sig", required=True, type=Path)
    parser.add_argument("--salida", required=True, type=Path)
    parser.add_argument("--pub-date", default=None, help="Fecha ISO UTC; por defecto, ahora.")
    args = parser.parse_args()

    fecha = args.pub_date or datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    manifiesto = {
        "version": args.version,
        "notes": args.notas,
        "pub_date": fecha,
        "platforms": {
            "windows-x86_64": {
                "url": args.url,
                "signature": firma_correcta(args.sig),
                "format": "nsis",
            }
        },
    }
    args.salida.parent.mkdir(parents=True, exist_ok=True)
    args.salida.write_text(
        json.dumps(manifiesto, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(f"latest.json escrito en {args.salida}")


if __name__ == "__main__":
    main()
