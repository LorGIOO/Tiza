//! Iconos de línea en un solo color, dibujados sobre una rejilla de 24 × 24, y formas.
use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

/// Trazos de cada icono: M mueve, L recta, C curva cúbica, Z cierra, O círculo (cx cy r) y
/// P punto relleno (cx cy r).
const DIBUJOS: &[(&str, &str)] = &[
    ("logo", "M7.6 14.4 L14.8 4.4 C15.6 3.4 19.6 6.2 18.8 7.4 L11.6 17.4 C10.6 18.6 6.8 16 7.6 14.4 Z M8.5 20 L18.5 20 P5.6 20 0.8 P3.2 19.6 0.6"),
    ("elige", "M6 3.5 L18.5 13.5 L12.6 14.2 L9.6 19.8 Z"),
    ("mano", "M8 12 L8 6.5 C8 5 10.2 5 10.2 6.5 L10.2 11 M10.2 10.5 L10.2 4.8 C10.2 3.3 12.5 3.3 12.5 4.8 L12.5 11 M12.5 10.5 L12.5 5.8 C12.5 4.3 14.8 4.3 14.8 5.8 L14.8 11.5 M14.8 11 L14.8 8 C14.8 6.6 17 6.6 17 8 L17 14.5 C17 18.5 15 20.5 12 20.5 C9.5 20.5 8.2 19.5 6.8 17 L4.4 13 C3.6 11.6 5.4 10.5 6.4 11.7 L8 13.6"),
    ("lapiz", "M4 20 L5.2 15.4 L16 4.6 C17 3.6 18.4 3.6 19.4 4.6 C20.4 5.6 20.4 7 19.4 8 L8.6 18.8 Z M14.2 6.4 L17.6 9.8"),
    ("marcador", "M4.5 20 L10 20 M6 16.5 L6.8 12.4 L15.6 3.6 L20.4 8.4 L11.6 17.2 L7.5 18 Z M8.6 10.8 L13.2 15.4"),
    ("tiza", "M5 15.5 L14.8 5.2 C15.9 4.1 17.2 4.4 18.2 5.4 C19.3 6.4 19.6 7.8 18.6 8.8 L8.4 19 C7 20.2 5.4 20 4.4 18.9 C3.6 17.9 3.9 16.6 5 15.5 Z M5 15.5 C6.6 15 8.8 17.2 8.4 19 M14 20.5 L15 20.5 M17 19.5 L18 19.5 M17.5 16.5 L18.2 16.5"),
    ("flecha", "M4.5 19.5 L19 5 M11 5 L19 5 L19 13"),
    ("goma", "M8.5 19.5 L4.6 15.6 C3.8 14.8 3.8 13.6 4.6 12.8 L12.8 4.6 C13.6 3.8 14.8 3.8 15.6 4.6 L19.4 8.4 C20.2 9.2 20.2 10.4 19.4 11.2 L11.1 19.5 Z M8.6 8.8 L15.2 15.4 M11 19.5 L20 19.5"),
    ("laser", "M5 19 L12.5 11.5 M16 3.5 L16 6 M20.5 8 L18 8 M19.2 4.8 L17.6 6.4 M12.8 4.8 L14.4 6.4 M19.2 11.2 L17.6 9.6 P15 9 1.5"),
    ("lazo", "M12 4.5 C17 4.5 20 7 20 10 C20 13 17 15.5 12 15.5 C10.8 15.5 9.7 15.4 8.7 15.1 M6 13.9 C4.7 12.9 4 11.5 4 10 C4 7 7 4.5 12 4.5 M7.3 12.8 C5.2 13.4 5.2 16.2 7.3 16 C9.2 15.8 9 12.6 7.3 12.8 M7.6 16 C7.8 18 7 19.4 5.4 20.2"),
    ("texto", "M5 7.5 L5 5 L19 5 L19 7.5 M12 5 L12 19 M9 19 L15 19"),
    ("nota", "M5 5 L19 5 L19 14 L14 19 L5 19 Z M19 14 L14 14 L14 19 M8 9 L16 9 M8 12.5 L12 12.5"),
    ("forma", "M4 9.5 L4 4 L13.5 4 L13.5 9 M9 15 C9 11.7 11.7 9 15 9 C18.3 9 21 11.7 21 15 C21 18.3 18.3 21 15 21 C11.7 21 9 18.3 9 15 Z"),
    ("conecta", "M4 4 L9 4 L9 9 L4 9 Z M15 15 L20 15 L20 20 L15 20 Z M6.5 9 L6.5 17.5 L15 17.5"),
    ("mate", "M10.5 19.5 C8 20.5 7.4 18.6 8 16 L10 7.5 C10.7 4.6 12.4 3.6 14.2 4.6 M6.5 10.5 L12.8 10.5 M14 12.5 L19.5 19 M19.5 12.5 L14 19"),
    ("nodos", "M3.5 5 L10 5 L10 10 L3.5 10 Z M3.5 14.5 L10 14.5 L10 19.5 L3.5 19.5 Z M15.5 9.5 L21 9.5 L21 15 L15.5 15 Z M10 7.5 C13 7.5 12.5 11 15.5 11 M10 17 C13 17 12.5 13.6 15.5 13.6"),
    ("hoja", "M4 5 L20 5 L20 19 L4 19 Z M4 9.6 L20 9.6 M4 14.3 L20 14.3 M9.5 5 L9.5 19 M14.8 5 L14.8 19"),
    ("grafica", "M4.5 4 L4.5 19.5 L20 19.5 M7.5 15.5 C10 15.5 10.5 7.5 13 7.5 C15.3 7.5 15.5 12 19.5 5.5"),
    ("parametrica", "M4 8 L15.5 8 L15.5 20 L4 20 Z M4 4.6 L15.5 4.6 M4 3 L4 6.2 M15.5 3 L15.5 6.2 M19.6 8 L19.6 20 M18 8 L21.2 8 M18 20 L21.2 20 P7.3 11.3 1.1 P12.2 11.3 1.1 P7.3 16.7 1.1 P12.2 16.7 1.1"),
    ("rectangulo", "M4 6.5 L20 6.5 L20 17.5 L4 17.5 Z"),
    ("circulo", "O12 12 7.6"),
    ("linea", "M5 19 L19 5"),
    ("cota", "M4 12 L20 12 M4 7.5 L4 16.5 M20 7.5 L20 16.5 M2.6 13.4 L5.4 10.6 M18.6 13.4 L21.4 10.6"),
    ("codigo", "M8.5 7 L3.5 12 L8.5 17 M15.5 7 L20.5 12 L15.5 17 M13.5 5 L10.5 19"),
    ("imagen", "M4 5 L20 5 L20 19 L4 19 Z M4 16 L9 11 L13 15 L15.5 12.5 L20 17 O15.2 9 1.4"),
    ("pdf", "M6 3.5 L14 3.5 L18.5 8 L18.5 20.5 L6 20.5 Z M14 3.5 L14 8 L18.5 8 M9 12 L15.5 12 M9 15 L15.5 15 M9 18 L13 18"),
    ("regla", "M3.5 15.5 L15.5 3.5 L20.5 8.5 L8.5 20.5 Z M7 12 L8.8 13.8 M9.6 9.4 L12.2 12 M12.2 6.8 L14 8.6"),
    ("compas", "O12 5 1.7 M11.3 6.6 L6 20 M12.7 6.6 L18 20 M8.4 14 C10.8 15.4 13.2 15.4 15.6 14 M12 3.3 L12 2"),
    ("escuadra", "M4.5 4 L4.5 19.5 L20 19.5 Z M8.5 12.8 L8.5 15.5 L11.3 15.5 Z"),
    ("unidades", "M4 7 L16.5 7 M13 3.5 L16.5 7 L13 10.5 M20 17 L7.5 17 M11 13.5 L7.5 17 L11 20.5"),
    ("fondo", "M4 4 L20 4 L20 20 L4 20 Z P8 8 0.9 P12 8 0.9 P16 8 0.9 P8 12 0.9 P12 12 0.9 P16 12 0.9 P8 16 0.9 P12 16 0.9 P16 16 0.9"),
    ("capas", "M12 4 L20.5 8.5 L12 13 L3.5 8.5 Z M3.5 12.3 L12 16.8 L20.5 12.3 M3.5 16 L12 20.5 L20.5 16"),
    ("mas", "M12 5 L12 19 M5 12 L19 12"),
    ("menos", "M5 12 L19 12"),
    ("puntos", "P6 12 1.4 P12 12 1.4 P18 12 1.4"),
    ("agarre", "P9.5 6 1.1 P14.5 6 1.1 P9.5 12 1.1 P14.5 12 1.1 P9.5 18 1.1 P14.5 18 1.1"),
    ("baja", "M7 10 L12 15 L17 10"),
    ("sube", "M7 14 L12 9 L17 14"),
    ("derecha", "M10 7 L15 12 L10 17"),
    ("menu", "M4.5 7 L19.5 7 M4.5 12 L19.5 12 M4.5 17 L19.5 17"),
    ("deshacer", "M8 5 L4 9 L8 13 M4 9 L14 9 C17.6 9 20 11.2 20 14.2 C20 17.2 17.6 19 14.5 19 L10 19"),
    ("rehacer", "M16 5 L20 9 L16 13 M20 9 L10 9 C6.4 9 4 11.2 4 14.2 C4 17.2 6.4 19 9.5 19 L14 19"),
    ("gente", "O9 8.2 3.2 M3 19 C3 15.2 5.6 13.4 9 13.4 C12.4 13.4 15 15.2 15 19 M15 5.3 C17.2 5 18.8 6.4 18.8 8.3 C18.8 10.1 17.4 11.4 15.6 11.4 M17.4 13.9 C19.7 14.6 21 16.4 21 19"),
    ("cerrar", "M6.5 6.5 L17.5 17.5 M17.5 6.5 L6.5 17.5"),
    ("minimiza", "M6 12.5 L18 12.5"),
    ("maximiza", "M6.5 6.5 L17.5 6.5 L17.5 17.5 L6.5 17.5 Z"),
    ("restaura", "M6 9 L15 9 L15 18 L6 18 Z M9 9 L9 6 L18 6 L18 15 L15 15"),
    ("borrar", "M4.5 7 L19.5 7 M9.5 7 L9.5 4.5 L14.5 4.5 L14.5 7 M6.5 7 L7.4 19.5 L16.6 19.5 L17.5 7 M10.3 10.5 L10.6 16.2 M13.7 10.5 L13.4 16.2"),
    ("duplicar", "M8.5 8.5 L19.5 8.5 L19.5 19.5 L8.5 19.5 Z M15.5 8.5 L15.5 4.5 L4.5 4.5 L4.5 15.5 L8.5 15.5"),
    ("delante", "M8 4 L20 4 L20 16 L8 16 Z M8 8.5 L4 8.5 L4 20 L15.5 20 L15.5 16"),
    ("detras", "M4 8 L16 8 L16 20 L4 20 Z M8.5 8 L8.5 4 L20 4 L20 15.5 L16 15.5"),
    ("fijar", "M6.5 11 L17.5 11 L17.5 20 L6.5 20 Z M8.7 11 L8.7 8 C8.7 3.4 15.3 3.4 15.3 8 L15.3 11"),
    ("soltar", "M6.5 11 L17.5 11 L17.5 20 L6.5 20 Z M8.7 11 L8.7 8 C8.7 4 14 3.4 15.1 6.6"),
    ("editar", "M4 20 L5.2 15.4 L16 4.6 C17 3.6 18.4 3.6 19.4 4.6 C20.4 5.6 20.4 7 19.4 8 L8.6 18.8 Z"),
    ("encuadrar", "M4 9 L4 4 L9 4 M15 4 L20 4 L20 9 M20 15 L20 20 L15 20 M9 20 L4 20 L4 15"),
    ("ampliar", "M13 4.5 L19.5 4.5 L19.5 11 M19.5 4.5 L13 11 M11 19.5 L4.5 19.5 L4.5 13 M4.5 19.5 L11 13"),
    ("pasos", "M9 6 L20 6 M9 12 L20 12 M9 18 L20 18 P5 6 1.3 P5 12 1.3 P5 18 1.3"),
    ("asistente", "M5 5 L10.5 5 L10.5 10.5 L5 10.5 Z M13.5 5 L19 5 L19 10.5 L13.5 10.5 Z M5 13.5 L10.5 13.5 L10.5 19 L5 19 Z M16.3 13.5 L16.3 19 M13.5 16.2 L19 16.2"),
    ("sol", "O12 12 3.6 M12 3.5 L12 5.5 M12 18.5 L12 20.5 M3.5 12 L5.5 12 M18.5 12 L20.5 12 M6 6 L7.4 7.4 M16.6 16.6 L18 18 M18 6 L16.6 7.4 M7.4 16.6 L6 18"),
    ("luna", "M19.5 14.2 C17.7 15.2 13.8 15.6 11.2 13 C8.6 10.4 8.8 6.6 9.8 4.5 C6.2 5.6 4 8.8 4.4 12.8 C4.8 16.8 8 19.8 12 19.8 C15.6 19.8 18.4 17.6 19.5 14.2 Z"),
    ("abrir", "M3.5 19 L3.5 5.5 L9 5.5 L11 8 L19 8 L19 11 M3.5 19 L6.6 11 L21.5 11 L18.6 19 Z"),
    ("guardar", "M4.5 4.5 L16.5 4.5 L19.5 7.5 L19.5 19.5 L4.5 19.5 Z M8 4.5 L8 9 L15 9 L15 4.5 M7.5 19.5 L7.5 13.5 L16.5 13.5 L16.5 19.5"),
    ("exportar", "M12 15 L12 4 M8 8 L12 4 L16 8 M5 13 L5 20 L19 20 L19 13"),
    ("ajustes", "M4 7 L13 7 M17 7 L20 7 M4 17 L7 17 M11 17 L20 17 O15 7 2 O9 17 2"),
    ("ojo", "M3 12 C6 7 9 5.6 12 5.6 C15 5.6 18 7 21 12 C18 17 15 18.4 12 18.4 C9 18.4 6 17 3 12 Z O12 12 2.8"),
    ("izq", "M4 6 L20 6 M4 10 L14 10 M4 14 L20 14 M4 18 L12 18"),
    ("centro", "M4 6 L20 6 M7 10 L17 10 M4 14 L20 14 M8 18 L16 18"),
    ("der", "M4 6 L20 6 M10 10 L20 10 M4 14 L20 14 M12 18 L20 18"),
    ("justifica", "M4 6 L20 6 M4 10 L20 10 M4 14 L20 14 M4 18 L20 18"),
    ("lista", "P5 7 1.4 P5 12 1.4 P5 17 1.4 M9 7 L20 7 M9 12 L20 12 M9 17 L20 17"),
    ("numerada", "M4 5.6 L5.4 4.8 L5.4 9 M3.8 15 C4.4 13.6 6.6 13.8 6.2 15.4 L3.8 18.6 L6.4 18.6 M10 7 L20 7 M10 12 L20 12 M10 17 L20 17"),
    ("deslizador", "M3.5 12 L9.5 12 M14.5 12 L20.5 12 O12 12 2.5"),
    ("dato", "M4 7 L15.5 7 L20 12 L15.5 17 L4 17 Z"),
    ("condicion", "M12 4 L20 12 L12 20 L4 12 Z M10 10.2 C10.4 8.2 14 8.4 13.8 10.4 C13.6 12 12 11.8 12 13.6 P12 15.8 0.9"),
    ("comprueba", "M4.5 12.5 L9.5 17.5 L19.5 6.5"),
    ("resultado", "M5 9.5 L19 9.5 M5 14.5 L19 14.5"),
    ("selector", "M4 6 L20 6 L20 18 L4 18 Z M12.5 10.5 L15 13.2 L17.5 10.5 M7 12 L10 12"),
    ("foto", "M4 8.4 L4 5.4 C4 4.5 4.5 4 5.4 4 L8.4 4 M15.6 4 L18.6 4 C19.5 4 20 4.5 20 5.4 L20 8.4 M20 15.6 L20 18.6 C20 19.5 19.5 20 18.6 20 L15.6 20 M8.4 20 L5.4 20 C4.5 20 4 19.5 4 18.6 L4 15.6 M8.2 8.6 C10.6 8.2 11 9.8 12 12 C13 14.2 13.4 15.8 15.8 15.4 M15.8 8.6 L8.2 15.4"),
    ("clip", "M19.5 11.2 L12 18.7 C10 20.7 7 20.7 5.2 18.9 C3.4 17.1 3.4 14.1 5.4 12.1 L13.2 4.3 C14.5 3 16.6 3 17.8 4.2 C19 5.4 19 7.5 17.7 8.8 L10 16.5 C9.3 17.2 8.3 17.2 7.7 16.6 C7.1 16 7.1 15 7.8 14.3 L14.6 7.5"),
    ("marco", "M7.5 3.5 L7.5 20.5 M16.5 3.5 L16.5 20.5 M3.5 7.5 L20.5 7.5 M3.5 16.5 L20.5 16.5"),
    ("documento", "M6 3.5 L14 3.5 L18.5 8 L18.5 20.5 L6 20.5 Z M14 3.5 L14 8 L18.5 8"),
    ("girar", "M19 9 C17.8 6.2 15.1 4.5 12 4.5 C7.9 4.5 4.5 7.9 4.5 12 C4.5 16.1 7.9 19.5 12 19.5 C15 19.5 17.6 17.7 18.8 15 M19.5 4.5 L19 9 L14.6 8.6"),
    ("al_izq", "M4 3.5 L4 20.5 M7.5 6 L20 6 L20 10.5 L7.5 10.5 Z M7.5 13.5 L14.5 13.5 L14.5 18 L7.5 18 Z"),
    ("al_der", "M20 3.5 L20 20.5 M4 6 L16.5 6 L16.5 10.5 L4 10.5 Z M9.5 13.5 L16.5 13.5 L16.5 18 L9.5 18 Z"),
    ("al_centro", "M12 3.5 L12 6 M12 10.5 L12 13.5 M12 18 L12 20.5 M5 6 L19 6 L19 10.5 L5 10.5 Z M8 13.5 L16 13.5 L16 18 L8 18 Z"),
    ("al_arriba", "M3.5 4 L20.5 4 M6 7.5 L10.5 7.5 L10.5 20 L6 20 Z M13.5 7.5 L18 7.5 L18 14.5 L13.5 14.5 Z"),
    ("al_abajo", "M3.5 20 L20.5 20 M6 4 L10.5 4 L10.5 16.5 L6 16.5 Z M13.5 9.5 L18 9.5 L18 16.5 L13.5 16.5 Z"),
    ("al_medio", "M3.5 12 L6 12 M10.5 12 L13.5 12 M18 12 L20.5 12 M6 5 L10.5 5 L10.5 19 L6 19 Z M13.5 8 L18 8 L18 16 L13.5 16 Z"),
    ("reparte_x", "M4 4 L4 20 M20 4 L20 20 M9.5 7 L14.5 7 L14.5 17 L9.5 17 Z"),
    ("reparte_y", "M4 4 L20 4 M4 20 L20 20 M7 9.5 L17 9.5 L17 14.5 L7 14.5 Z"),
    ("cuadricula", "M4 4 L10 4 L10 10 L4 10 Z M14 4 L20 4 L20 10 L14 10 Z M4 14 L10 14 L10 20 L4 20 Z M14 14 L20 14 L20 20 L14 20 Z"),
    ("bloque", "M9 6.5 L4 12 L9 17.5 M15 6.5 L20 12 L15 17.5"),
    ("mano", "M8 12.5 L8 6.6 C8 5 10.2 5 10.2 6.6 L10.2 11 L10.2 5 C10.2 3.4 12.5 3.4 12.5 5 L12.5 11 L12.5 6 C12.5 4.5 14.7 4.5 14.7 6 L14.7 11.5 L14.7 8 C14.7 6.5 16.9 6.5 16.9 8 L16.9 14.5 C16.9 18.5 14.7 20.5 11.8 20.5 C9 20.5 7.8 19.2 6.6 17 L4.4 13.2 C3.8 11.8 5.4 10.8 6.4 12 L8 14"),
    ("lupa", "O10.5 10.5 6 M15 15 L20 20 M8 10.5 L13 10.5 M10.5 8 L10.5 13"),
    ("rotulo", "P7 17 1.9 M9 15 L12 12 M12 5 L20.5 5 L20.5 12 L12 12 Z"),
    ("recta_v", "M12 3.5 L12 6.5 M12 9 L12 12 M12 14.5 L12 17.5 M4.5 4 L4.5 19.5 L20 19.5"),
    ("recta_h", "M7 11 L10 11 M12.5 11 L15.5 11 M18 11 L20.5 11 M4.5 4 L4.5 19.5 L20 19.5"),
    ("anima", "M8 5.5 L18.5 12 L8 18.5 Z"),
    ("para", "M8 6 L8 18 M16 6 L16 18"),
    ("info", "O12 12 8 M12 11 L12 16 P12 8 1"),
];

/// Dibuja un icono centrado en `r`.
pub(crate) fn icono(p: &Painter, r: Rect, n: &str, t: Color32) {
    let Some((_, d)) = DIBUJOS.iter().find(|x| x.0 == n) else { return };
    let k = r.width().min(r.height()) / 24.0;
    let o = r.center() - vec2(12.0, 12.0) * k;
    let st = Stroke::new((1.6 * k).clamp(1.0, 6.0), t);
    let mut it = d.split_ascii_whitespace().peekable();
    let mut v: Vec<Pos2> = vec![];
    let suelta = |v: &mut Vec<Pos2>, cierra: bool| {
        if v.len() > 1 {
            p.add(if cierra { Shape::closed_line(std::mem::take(v), st) } else { Shape::line(std::mem::take(v), st) });
        }
        v.clear();
    };
    while let Some(w) = it.next() {
        let (c, x) = w.split_at(1);
        let num = |x: &str| x.parse::<f32>().unwrap_or(0.0);
        let a = if x.is_empty() { 0.0 } else { num(x) };
        let mut otro = || it.next().and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0);
        match c {
            "M" | "L" => {
                if c == "M" {
                    suelta(&mut v, false);
                }
                v.push(o + vec2(a, otro()) * k);
            }
            "C" => {
                let q = [a, otro(), otro(), otro(), otro(), otro()];
                let Some(p0) = v.last().copied() else { continue };
                let (p1, p2, p3) = (o + vec2(q[0], q[1]) * k, o + vec2(q[2], q[3]) * k, o + vec2(q[4], q[5]) * k);
                for i in 1..=10 {
                    let t = i as f32 / 10.0;
                    let u = 1.0 - t;
                    v.push((p0.to_vec2() * u * u * u + p1.to_vec2() * 3.0 * u * u * t + p2.to_vec2() * 3.0 * u * t * t + p3.to_vec2() * t * t * t).to_pos2());
                }
            }
            "Z" => suelta(&mut v, true),
            "O" => {
                let (y, r) = (otro(), otro());
                p.circle_stroke(o + vec2(a, y) * k, r * k, st);
            }
            "P" => {
                let (y, r) = (otro(), otro());
                p.circle_filled(o + vec2(a, y) * k, r * k, t);
            }
            _ => {}
        }
    }
    suelta(&mut v, false);
}

/// Contorno de una forma dentro de `r`.
pub(crate) fn contorno(forma: u8, r: Rect) -> Vec<Pos2> {
    let q = |x: f32, y: f32| pos2(r.min.x + r.width() * x, r.min.y + r.height() * y);
    let arco = |c: Pos2, rx: f32, ry: f32, a: f32, b: f32, n: usize| -> Vec<Pos2> { (0..=n).map(|i| a + (b - a) * i as f32 / n as f32).map(|t| c + vec2(rx * t.cos(), ry * t.sin())).collect() };
    use std::f32::consts::{PI, TAU};
    match forma {
        1 => {
            let k = (r.width().min(r.height()) * 0.18).min(28.0);
            let c = [(r.max.x - k, r.min.y + k, -PI / 2.0), (r.max.x - k, r.max.y - k, 0.0), (r.min.x + k, r.max.y - k, PI / 2.0), (r.min.x + k, r.min.y + k, PI)];
            c.iter().flat_map(|c| arco(pos2(c.0, c.1), k, k, c.2, c.2 + PI / 2.0, 8)).collect()
        }
        2 => {
            let mut v = arco(r.center(), r.width() / 2.0, r.height() / 2.0, 0.0, TAU, 64);
            v.pop();
            v
        }
        3 => vec![q(0.5, 0.0), q(1.0, 1.0), q(0.0, 1.0)],
        4 => vec![q(0.5, 0.0), q(1.0, 0.5), q(0.5, 1.0), q(0.0, 0.5)],
        5 => vec![q(0.22, 0.0), q(1.0, 0.0), q(0.78, 1.0), q(0.0, 1.0)],
        6 => vec![q(0.25, 0.0), q(0.75, 0.0), q(1.0, 0.5), q(0.75, 1.0), q(0.25, 1.0), q(0.0, 0.5)],
        7 => (0..10).map(|i| (i as f32 * PI / 5.0 - PI / 2.0, if i % 2 == 0 { 0.5 } else { 0.21 })).map(|(a, k)| q(0.5 + k * a.cos(), 0.5 + k * a.sin())).collect(),
        8 => vec![q(0.0, 0.28), q(0.6, 0.28), q(0.6, 0.0), q(1.0, 0.5), q(0.6, 1.0), q(0.6, 0.72), q(0.0, 0.72)],
        9 => vec![q(0.0, 0.0), q(1.0, 0.0), q(1.0, 0.76), q(0.42, 0.76), q(0.22, 1.0), q(0.22, 0.76), q(0.0, 0.76)],
        10 => vec![q(0.18, 0.0), q(0.82, 0.0), q(1.0, 1.0), q(0.0, 1.0)],
        11 => vec![q(0.33, 0.0), q(0.67, 0.0), q(0.67, 0.33), q(1.0, 0.33), q(1.0, 0.67), q(0.67, 0.67), q(0.67, 1.0), q(0.33, 1.0), q(0.33, 0.67), q(0.0, 0.67), q(0.0, 0.33), q(0.33, 0.33)],
        _ => vec![r.min, r.right_top(), r.max, r.left_bottom()],
    }
}
pub(crate) const FORMAS: [(&str, &str); 12] = [
    ("Rectángulo", "Rectangle"),
    ("Rectángulo redondeado", "Rounded rectangle"),
    ("Elipse", "Ellipse"),
    ("Triángulo", "Triangle"),
    ("Rombo", "Diamond"),
    ("Paralelogramo", "Parallelogram"),
    ("Hexágono", "Hexagon"),
    ("Estrella", "Star"),
    ("Flecha", "Block arrow"),
    ("Bocadillo", "Speech bubble"),
    ("Trapecio", "Trapezoid"),
    ("Cruz", "Cross"),
];
/// Rellena un contorno visto entero desde su centro (todas las formas de la pizarra).
pub(crate) fn forma(p: &Painter, forma: u8, r: Rect, relleno: Option<Color32>, borde: Stroke) {
    let v = contorno(forma, r);
    if let Some(c) = relleno {
        let centro = if forma == 9 { pos2(r.center().x, r.min.y + r.height() * 0.4) } else { r.center() };
        let mut m = Mesh::default();
        m.colored_vertex(centro, c);
        v.iter().for_each(|q| m.colored_vertex(*q, c));
        let n = v.len() as u32;
        (0..n).for_each(|i| m.add_triangle(0, 1 + i, 1 + (i + 1) % n));
        p.add(Shape::mesh(m));
        // El borde del mismo color suaviza el dentado de la malla.
        if borde.width <= 0.0 {
            p.add(Shape::closed_line(v, Stroke::new(1.0, c)));
            return;
        }
    }
    if borde.width > 0.0 {
        p.add(Shape::closed_line(v, borde));
    }
}
