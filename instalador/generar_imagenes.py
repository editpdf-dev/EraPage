"""Genera las imagenes BMP que usa el instalador NSIS de EraPage.

Necesita Pillow (`pip install pillow`). Uso, desde la raiz del proyecto:
    python instalador/generar_imagenes.py

Salidas en instalador/:
  - bienvenida.bmp: pantalla de carga (splash) con el banner, 800x450.
  - lateral.bmp: imagen lateral de Bienvenida y Finalizar, 164x314.
  - cabecera.bmp: cabecera de las demas paginas, 150x57.

Los BMP son de 24 bits sin transparencia, como piden los plugins de NSIS.
"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

RAIZ = Path(__file__).resolve().parent.parent
SALIDA = Path(__file__).resolve().parent
FUENTES = RAIZ / "assets" / "fonts"

# Colores de la marca (tomados del banner y del icono).
CLARO = (181, 117, 255)
MEDIO = (124, 63, 208)
OSCURO = (82, 26, 154)
LAVANDA = (233, 219, 255)


def fuente(nombre: str, tamano: int) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(str(FUENTES / nombre), tamano)


def degradado(ancho: int, alto: int, arriba: tuple, abajo: tuple) -> Image.Image:
    columna = Image.new("RGB", (1, alto))
    for y in range(alto):
        t = y / max(alto - 1, 1)
        columna.putpixel(
            (0, y),
            tuple(round(a + (b - a) * t) for a, b in zip(arriba, abajo)),
        )
    return columna.resize((ancho, alto))


def puntos(imagen: Image.Image, color: tuple, radio: int, paso: int, alfa: int, zonas) -> None:
    """Dibuja una trama de puntos suave dentro de las zonas (x0, y0, x1, y1)."""
    capa = Image.new("RGBA", imagen.size, (0, 0, 0, 0))
    dibujo = ImageDraw.Draw(capa)
    for x0, y0, x1, y1 in zonas:
        for y in range(y0, y1, paso):
            for x in range(x0, x1, paso):
                desplazamiento = (paso // 2) if ((y - y0) // paso) % 2 else 0
                dibujo.ellipse(
                    (x + desplazamiento - radio, y - radio, x + desplazamiento + radio, y + radio),
                    fill=(*color, alfa),
                )
    imagen.paste(Image.alpha_composite(imagen.convert("RGBA"), capa).convert("RGB"))


def mosaico(icono: Image.Image, lado: int, radio: int = 0) -> Image.Image:
    """Icono cuadrado con esquinas redondeadas (si radio > 0) y transparencia."""
    icono = icono.resize((lado, lado), Image.LANCZOS).convert("RGBA")
    if radio > 0:
        mascara = Image.new("L", (lado * 4, lado * 4), 0)
        ImageDraw.Draw(mascara).rounded_rectangle(
            (0, 0, lado * 4 - 1, lado * 4 - 1), radius=radio * 4, fill=255
        )
        icono.putalpha(mascara.resize((lado, lado), Image.LANCZOS))
    return icono


def pegar_con_sombra(base: Image.Image, capa: Image.Image, x: int, y: int) -> None:
    sombra = Image.new("RGBA", base.size, (0, 0, 0, 0))
    alfa = capa.getchannel("A")
    negra = Image.new("RGBA", capa.size, (30, 8, 60, 90))
    negra.putalpha(alfa.point(lambda a: a * 90 // 255))
    sombra.paste(negra, (x, y + 4))
    sombra = sombra.filter(ImageFilter.GaussianBlur(5))
    base.paste(Image.alpha_composite(base.convert("RGBA"), sombra).convert("RGB"))
    base.paste(capa, (x, y), capa)


def texto_centrado(dibujo: ImageDraw.ImageDraw, ancho: int, y: int, texto: str, font, color) -> None:
    caja = dibujo.textbbox((0, 0), texto, font=font)
    dibujo.text(((ancho - (caja[2] - caja[0])) / 2 - caja[0], y), texto, font=font, fill=color)


def bienvenida(banner: Image.Image) -> None:
    """Pantalla de carga: el banner a 800x450."""
    banner.resize((800, 450), Image.LANCZOS).save(SALIDA / "bienvenida.bmp", "BMP")


def lateral(icono: Image.Image) -> None:
    """Imagen lateral de 164x314 (Bienvenida y Finalizar)."""
    ancho, alto = 164, 314
    imagen = degradado(ancho, alto, CLARO, OSCURO)
    puntos(imagen, (255, 255, 255), 2, 18, 26, [(0, 0, ancho, 240), (0, 240, ancho, alto)])

    lado = 124
    capa = mosaico(icono, lado, radio=24)
    pegar_con_sombra(imagen, capa, (ancho - lado) // 2, 26)

    dibujo = ImageDraw.Draw(imagen)
    texto_centrado(dibujo, ancho, 172, "EraPage", fuente("IBMPlexSans-SemiBold.ttf", 30), (255, 255, 255))
    texto_centrado(
        dibujo, ancho, 214, "EDITION & MANAGEMENT PDF", fuente("IBMPlexSans-Medium.ttf", 8), LAVANDA
    )
    # Linea decorativa corta bajo el texto.
    dibujo.rounded_rectangle(
        (ancho // 2 - 18, 232, ancho // 2 + 18, 235), radius=2, fill=LAVANDA
    )
    texto_centrado(
        dibujo, ancho, 266, "PDF editor", fuente("IBMPlexSans-Regular.ttf", 10), LAVANDA
    )
    texto_centrado(
        dibujo, ancho, 282, "Windows 10 / 11 (64 bits)", fuente("IBMPlexSans-Regular.ttf", 9), LAVANDA
    )
    imagen.save(SALIDA / "lateral.bmp", "BMP")


def cabecera(icono: Image.Image) -> None:
    """Cabecera de 150x57 con la mascota y el nombre."""
    ancho, alto = 150, 57
    imagen = degradado(ancho, alto, (196, 143, 255), MEDIO)
    capa = mosaico(icono, 41, radio=10)
    pegar_con_sombra(imagen, capa, 8, 8)
    dibujo = ImageDraw.Draw(imagen)
    dibujo.text((56, 12), "EraPage", font=fuente("IBMPlexSans-SemiBold.ttf", 20), fill=(255, 255, 255))
    dibujo.text(
        (57, 36), "EDITION & MANAGEMENT PDF", font=fuente("IBMPlexSans-Medium.ttf", 5), fill=LAVANDA
    )
    imagen.save(SALIDA / "cabecera.bmp", "BMP")


def main() -> None:
    banner = Image.open(RAIZ / "assets" / "erapage-banner.png").convert("RGB")
    icono = Image.open(RAIZ / "icons" / "icon.png").convert("RGBA")
    bienvenida(banner)
    lateral(icono)
    cabecera(icono)
    for nombre in ("bienvenida", "lateral", "cabecera"):
        with Image.open(SALIDA / f"{nombre}.bmp") as im:
            print(nombre, im.size, im.mode)


if __name__ == "__main__":
    main()
