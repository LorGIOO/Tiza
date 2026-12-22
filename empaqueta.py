# Prepara el zip de una versión: programa, créditos y licencias de todo lo que lleva dentro.
# Uso: python empaqueta.py 1.0.0   (después de ./compilar.ps1; deja el zip en .build)
import json, pathlib, subprocess, sys, zipfile

raiz = pathlib.Path(__file__).resolve().parent
app = raiz / 'app'
m = json.loads(subprocess.run(['cargo', '+1.95.0', 'metadata', '--format-version', '1', '--filter-platform', 'x86_64-pc-windows-msvc'], cwd=app, capture_output=True, check=True).stdout)
paquetes = {p['id']: p for p in m['packages']}
nodos = {n['id']: n for n in m['resolve']['nodes']}
pila, usados = [i for i, p in paquetes.items() if p['name'] == 'tiza'], set()
while pila:
    i = pila.pop()
    if i not in usados:
        usados.add(i)
        pila += [d['pkg'] for d in nodos[i]['deps'] if any(k['kind'] is None for k in d['dep_kinds'])]
textos, sin = {}, []
for p in sorted((paquetes[i] for i in usados), key=lambda p: p['name']):
    d = pathlib.Path(p['manifest_path']).parent
    fs = [f for f in sorted(d.iterdir()) if f.is_file() and f.name.lower().startswith(('license', 'licence', 'copying', 'notice', 'unlicense', 'copyright'))]
    quien = f"{p['name']} {p['version']} ({p['license'] or 'ver su archivo'}) {p['repository'] or ''}"
    if not fs:
        sin.append(quien)
    for f in fs:
        textos.setdefault(f.read_text('utf8', 'replace').strip(), []).append(f'{quien} · {f.name}')
raya = '\n' + '-' * 90 + '\n'
lic = 'Bibliotecas que lleva Tiza.exe y sus licencias\n' + ''.join(raya + '\n'.join(q) + '\n\n' + t + '\n' for t, q in textos.items())
if sin:
    lic += raya + 'Sin texto propio en el paquete; se usan con la licencia indicada:\n' + '\n'.join(sin) + '\n'
z = raiz / '.build' / f'Tiza-{sys.argv[1]}-windows-x64.zip'
with zipfile.ZipFile(z, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as a:
    a.write(raiz / 'Tiza.exe', 'Tiza/Tiza.exe')
    a.write(raiz / 'CREDITOS.txt', 'Tiza/CREDITOS.txt')
    for f in ['LICENSE-MIT', 'LICENSE-APACHE', 'NOTICE', 'ATTRIBUTION.md']:
        a.write(app / f, 'Tiza/licencias/' + f)
    for f in (app / 'assets/fonts').glob('OFL-*.txt'):
        a.write(f, 'Tiza/licencias/' + f.name)
    for f in ['LICENSE-MIT', 'LICENSE-APACHE']:
        a.write(next(raiz.glob('egui-*')) / f, 'Tiza/licencias/egui-' + f)
    a.writestr('Tiza/licencias/bibliotecas.txt', lic)
print(z, z.stat().st_size, len(usados), 'bibliotecas,', len(sin), 'sin texto:', *sin, sep='\n')
