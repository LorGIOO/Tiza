# Reúne en LICENCIAS.txt las licencias de todo lo que llevan dentro los programas y la web.
# Uso: python licencias.py   (cada vez que cambien las dependencias)
import json, pathlib, subprocess

raiz = pathlib.Path(__file__).resolve().parent
app = raiz / 'app'
usados = {}
for destino in ['x86_64-pc-windows-msvc', 'x86_64-unknown-linux-gnu', 'wasm32-unknown-unknown']:
    m = json.loads(subprocess.run(['cargo', '+1.95.0', 'metadata', '--format-version', '1', '--filter-platform', destino], cwd=app, capture_output=True, check=True).stdout)
    paquetes = {p['id']: p for p in m['packages']}
    nodos = {n['id']: n for n in m['resolve']['nodes']}
    pila, vistos = [i for i, p in paquetes.items() if p['name'] in ('tiza', 'lector-web')], set()
    while pila:
        i = pila.pop()
        if i not in vistos:
            vistos.add(i)
            usados[i] = paquetes[i]
            pila += [d['pkg'] for d in nodos[i]['deps'] if any(k['kind'] is None for k in d['dep_kinds'])]
textos, sin = {}, []
for p in sorted(usados.values(), key=lambda p: (p['name'], p['version'])):
    d = pathlib.Path(p['manifest_path']).parent
    fs = [f for f in sorted(d.iterdir()) if f.is_file() and f.name.lower().startswith(('license', 'licence', 'copying', 'notice', 'unlicense', 'copyright'))]
    quien = f"{p['name']} {p['version']} ({p['license'] or 'ver su archivo'}) {p['repository'] or ''}"
    if not fs:
        sin.append(quien)
    for f in fs:
        textos.setdefault('\n'.join(x.rstrip() for x in f.read_text('utf8', 'replace').strip().splitlines()), []).append(f'{quien} · {f.name}')
raya = '\n' + '-' * 90 + '\n'
lic = 'Bibliotecas que llevan dentro Tiza para Windows, Linux y Android y su versión web, con sus licencias.\nLos demás créditos están en CREDITOS.txt y en app/ATTRIBUTION.md.\n' + ''.join(raya + '\n'.join(q) + '\n\n' + t + '\n' for t, q in textos.items())
if sin:
    lic += raya + 'Sin texto propio en el paquete; se usan con la licencia indicada:\n' + '\n'.join(sin) + '\n'
(raiz / 'LICENCIAS.txt').write_text(lic, 'utf8', newline='\n')
print(len(usados), 'bibliotecas,', len(sin), 'sin texto propio')
