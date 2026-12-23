# Hace la app de Android con las herramientas del SDK, sin Gradle.
# Uso: python android/compila.py 1.1.0 <carpeta de la web ya compilada> <salida.apk>
# La firma sale de TIZA_FIRMA (almacén) y TIZA_FIRMA_CLAVE (archivo con su contraseña), que no están en el repositorio.
import os, pathlib, shutil, subprocess, sys, zipfile
from PIL import Image

aqui = pathlib.Path(__file__).resolve().parent
version, web, salida = sys.argv[1], pathlib.Path(sys.argv[2]).resolve(), pathlib.Path(sys.argv[3]).resolve()
sdk = pathlib.Path(os.environ.get('ANDROID_HOME') or pathlib.Path(os.environ['LOCALAPPDATA']) / 'Android/Sdk')
bt = sdk / 'build-tools/36.0.0'
jar = sdk / 'platforms/android-36/android.jar'
exe, bat = ('.exe', '.bat') if os.name == 'nt' else ('', '')
obra = aqui.parent / '.build/android'
shutil.rmtree(obra, ignore_errors=True)
for d in ['res', 'gen', 'clases', 'dex', 'assets/web']:
    (obra / d).mkdir(parents=True)
def corre(*a):
    subprocess.run([str(x) for x in a], check=True)

# Recursos: el icono sale del de la app.
shutil.copytree(aqui / 'res', obra / 'res', dirs_exist_ok=True)
icono = Image.open(aqui.parent / 'app/assets/app-icon/icono-512.png').convert('RGBA')
for n, lado in [('mdpi', 48), ('hdpi', 72), ('xhdpi', 96), ('xxhdpi', 144), ('xxxhdpi', 192)]:
    d = obra / f'res/mipmap-{n}'
    d.mkdir()
    # El fondo es del mismo color que el icono: así el borde queda fuera de la forma que ponga cada móvil.
    lienzo, m = round(lado * 108 / 48), round(lado * 88 / 48)
    frente = Image.new('RGBA', (lienzo, lienzo))
    frente.paste(icono.resize((m, m), Image.LANCZOS), ((lienzo - m) // 2,) * 2)
    frente.save(d / 'frente.png')
for f in web.rglob('*'):
    # En la app no hace falta el modo sin conexión de la web.
    if f.is_file() and f.name != 'sw.js':
        d = obra / 'assets/web' / f.relative_to(web)
        d.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(f, d)
a, b, c = (int(x) for x in version.split('.'))
corre(bt / f'aapt2{exe}', 'compile', '--dir', obra / 'res', '-o', obra / 'res.zip')
corre(bt / f'aapt2{exe}', 'link', '-o', obra / 'base.apk', '-I', jar, '--manifest', aqui / 'AndroidManifest.xml', '--java', obra / 'gen', '-A', obra / 'assets',
      '--min-sdk-version', '29', '--target-sdk-version', '34', '--version-code', a * 10000 + b * 100 + c, '--version-name', version, obra / 'res.zip')
fuentes = [*(aqui / 'src').rglob('*.java'), *(obra / 'gen').rglob('*.java')]
corre('javac', '-encoding', 'utf8', '-nowarn', '--release', '11', '-cp', jar, '-d', obra / 'clases', *fuentes)
corre(bt / f'd8{bat}', '--release', '--min-api', '29', '--lib', jar, '--output', obra / 'dex', *(obra / 'clases').rglob('*.class'))
with zipfile.ZipFile(obra / 'base.apk', 'a', zipfile.ZIP_DEFLATED) as z:
    z.write(obra / 'dex/classes.dex', 'classes.dex')
corre(bt / f'zipalign{exe}', '-f', '-p', '4', obra / 'base.apk', obra / 'lista.apk')
corre(bt / f'apksigner{bat}', 'sign', '--ks', os.environ['TIZA_FIRMA'], '--ks-pass', 'file:' + os.environ['TIZA_FIRMA_CLAVE'], '--out', salida, obra / 'lista.apk')
print(salida, salida.stat().st_size)
