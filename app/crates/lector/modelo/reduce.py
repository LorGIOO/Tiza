# Hace mira.onnx, escribe.onnx y piezas.txt a partir de Pix2Text MFR 1.5.
# Uso: python reduce.py <carpeta con encoder_model.onnx, decoder_model.onnx y tokenizer.json> <salida>
# Los pesos se guardan en 8 bits y se despliegan al cargar. El descodificador se vuelve a montar para que
# recuerde lo ya escrito: cada pieza cuesta lo mismo, por larga que sea la fórmula.
import json, sys
import numpy as np, onnx
from onnx import TensorProto as T, helper as h, numpy_helper as nh

de, a = sys.argv[1], sys.argv[2]
CAPAS, D, CAB = 6, 256, 8


class Red:
    def __init__(s, nodos=(), ini=()):
        s.n, s.i, s.k = list(nodos), list(ini), 0

    def op(s, tipo, *ent, sale=None, **at):
        s.k += 1
        sale = sale or f't{s.k}_{tipo}'
        s.n.append(h.make_node(tipo, list(ent), [sale], **at))
        return sale

    def cte(s, v, tipo=np.float32):
        s.k += 1
        s.i.append(nh.from_array(np.asarray(v, tipo), f'c{s.k}'))
        return s.i[-1].name

    def peso(s, v, eje=-1):
        """Peso en 8 bits, con una escala por salida."""
        s.k += 1
        n, eje = f'w{s.k}', eje % v.ndim
        e = np.abs(v).max(axis=tuple(i for i in range(v.ndim) if i != eje), keepdims=True) / 127
        e[e == 0] = 1
        s.i += [nh.from_array(np.round(v / e).astype(np.int8), n + 'q'), nh.from_array(e.reshape(-1).astype(np.float32), n + 'e')]
        return s.op('DequantizeLinear', n + 'q', n + 'e', sale=n, axis=eje)

    def guarda(s, nombre, ent, sal):
        m = h.make_model(h.make_graph(s.n, 'lector', ent, sal, s.i), opset_imports=[h.make_opsetid('', 17)], ir_version=8)
        onnx.checker.check_model(m, full_check=True)
        onnx.save(m, f'{a}/{nombre}')


# ---- Lo que hay en el descodificador original.
g = onnx.load(f'{de}/decoder_model.onnx').graph
ini = {t.name: nh.to_array(t) for t in g.initializer}
P = {}
for n in g.node:
    if n.op_type == 'MatMul' and n.input[1] in ini:
        P[n.name.replace('/decoder/decoder/', '').replace('/decoder/', '').removesuffix('/MatMul').replace('/', '.')] = ini[n.input[1]]
B = lambda s: ini['decoder.model.decoder.' + s]


def recta(r, x, n):
    return r.op('Add', r.op('MatMul', x, r.peso(P[n])), r.cte(B(n + '.bias')))


def norma(r, x, n):
    return r.op('LayerNormalization', x, r.cte(B(n + '.weight')), r.cte(B(n + '.bias')), axis=-1, epsilon=1e-5)


def cabezas(r, x):
    return r.op('Transpose', r.op('Reshape', x, r.cte([1, -1, CAB, D // CAB], np.int64)), perm=[0, 2, 1, 3])


def atiende(r, q, k, v):
    p = r.op('MatMul', q, r.op('Transpose', k, perm=[0, 1, 3, 2]))
    p = r.op('Softmax', r.op('Mul', p, r.cte((D // CAB) ** -0.5)), axis=-1)
    return r.op('Reshape', r.op('Transpose', r.op('MatMul', p, v), perm=[0, 2, 1, 3]), r.cte([1, -1, D], np.int64))


f4 = lambda n, *d: h.make_tensor_value_info(n, T.FLOAT, list(d))
pasado = lambda n, t: f4(n, 1, CAB, t, D // CAB)

# ---- Mirar: la imagen, y lo que cada capa del descodificador necesita de ella.
e = onnx.load(f'{de}/encoder_model.onnx')
r = Red()
for t in e.graph.initializer:
    v = nh.to_array(t)
    if v.dtype == np.float32 and v.size >= 4096 and v.ndim >= 2:
        w = r.peso(v, 0 if v.ndim == 4 else -1)
        r.op('Identity', w, sale=t.name)
    else:
        r.i.append(t)
r.n += e.graph.node
visto, sal = e.graph.output[0].name, []
for c in range(CAPAS):
    for x in 'kv':
        y = cabezas(r, recta(r, visto, f'layers.{c}.encoder_attn.{x}_proj'))
        r.op('Identity', y, sale=f'm{x}{c}')
        sal.append(pasado(f'm{x}{c}', 'n'))
r.guarda('mira.onnx', [f4(e.graph.input[0].name, 1, 3, 384, 384)], sal)

# ---- Escribir: una pieza cada vez.
r = Red()
x = r.op('Mul', r.op('Gather', r.peso(B('embed_tokens.weight'), 0), 'pieza'), r.cte(D ** 0.5))
x = r.op('Add', x, r.op('Gather', r.peso(B('embed_positions.weight'), 0), r.op('Add', 'sitio', r.cte([[2]], np.int64))))
x = norma(r, x, 'layernorm_embedding')
ent = [h.make_tensor_value_info(n, T.INT64, [1, 1]) for n in ('pieza', 'sitio')]
sal = [f4('nota', 1, 1, len(B('embed_tokens.weight')))]
for c in range(CAPAS):
    n = f'layers.{c}.'
    kv = []
    for y in 'kv':
        z = cabezas(r, recta(r, x, n + f'self_attn.{y}_proj'))
        kv.append(r.op('Concat', f'a{y}{c}', z, sale=f's{y}{c}', axis=2))
        ent += [pasado(f'a{y}{c}', 't'), pasado(f'm{y}{c}', 'n')]
        sal.append(pasado(f's{y}{c}', 't1'))
    q = cabezas(r, recta(r, x, n + 'self_attn.q_proj'))
    x = norma(r, r.op('Add', x, recta(r, atiende(r, q, *kv), n + 'self_attn.out_proj')), n + 'self_attn_layer_norm')
    q = cabezas(r, recta(r, x, n + 'encoder_attn.q_proj'))
    x = norma(r, r.op('Add', x, recta(r, atiende(r, q, f'mk{c}', f'mv{c}'), n + 'encoder_attn.out_proj')), n + 'encoder_attn_layer_norm')
    x = norma(r, r.op('Add', x, recta(r, r.op('Relu', recta(r, x, n + 'fc1')), n + 'fc2')), n + 'final_layer_norm')
r.op('MatMul', x, r.peso(P['output_projection']), sale='nota')
r.guarda('escribe.onnx', ent, sal)

# ---- Piezas, una por línea y en hexadecimal, porque algunas son medio carácter.
v = json.load(open(f'{de}/tokenizer.json', encoding='utf8'))['model']['vocab']
bs = [*range(33, 127), *range(161, 173), *range(174, 256)]
resto = [b for b in range(256) if b not in bs]
byte = {**{chr(b): b for b in bs}, **{chr(256 + k): b for k, b in enumerate(resto)}}
with open(f'{a}/piezas.txt', 'w', newline='\n') as f:
    for s, i in sorted(v.items(), key=lambda x: x[1]):
        f.write(('' if i < 5 else bytes(byte[c] for c in s).hex()) + '\n')
