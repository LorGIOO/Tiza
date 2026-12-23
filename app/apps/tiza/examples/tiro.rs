//! Capturas de la app sin abrir ventana: `cargo run -p tiza --example tiro -- guion.jsonl`.
//!
//! Cada línea del guion es un paso: `{"do": …}` (órdenes de la pizarra), `{"click": [x, y]}`,
//! `{"dbl": …}`, `{"drag": [x0, y0, x1, y1]}`, `{"sujeta": […]}` (sin soltar), `{"suelta": [x, y]}`, `{"right": …}`, `{"text": "…"}`, `{"key": "Enter"}`,
//! `{"wait": ms}`, `{"exporta": "svg", "a": "ruta"}` y `{"shot": "ruta.png"}`.
use egui::{Event, Modifiers, PointerButton, pos2, vec2};

type H<'a> = egui_kittest::Harness<'a, tiza::App>;
fn mods(l: &serde_json::Value) -> Modifiers {
    let on = |k: &str| l.get(k).and_then(serde_json::Value::as_bool).unwrap_or(false);
    Modifiers { alt: on("alt"), ctrl: on("ctrl"), shift: on("shift"), command: on("ctrl"), ..Default::default() }
}
fn evento(h: &mut H<'_>, e: Event, m: Modifiers) {
    h.input_mut().events.extend([Event::ModifiersChanged(m), e]);
    h.step();
}
fn main() {
    let p = std::env::args().nth(1).expect("guion.jsonl");
    let s = std::fs::read_to_string(&p).expect("guion");
    let v: Vec<serde_json::Value> = s.lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l).expect("json")).collect();
    let num = |k: &str, d: f64| v.iter().find_map(|l| l.get(k).and_then(serde_json::Value::as_f64)).unwrap_or(d) as f32;
    let ctx = egui::Context::default();
    let a = tiza::App::new(&ctx, None, None);
    let listo = std::cell::Cell::new(false);
    let mut h: H<'_> = egui_kittest::Harness::builder().with_size(vec2(num("ancho", 1440.0), num("alto", 900.0))).with_pixels_per_point(num("ppp", 1.5)).with_max_steps(1_000_000).with_accessibility_check(false).wgpu().build_ui_state(
        |ui, a: &mut tiza::App| {
            if !listo.get() {
                a.prepara(ui.ctx());
                listo.set(true);
                return;
            }
            a.muestra(ui);
        },
        a,
    );
    h.input_mut().max_texture_side = Some(8192);
    h.run_steps(6);
    for l in &v {
        let m = mods(l);
        if l.get("do").is_some() {
            // `de` y `cual`: el enlace que ha dejado otra captura en un archivo.
            let mut l = l.clone();
            if let Some(p) = l.get("de").and_then(|v| v.as_str()).map(str::to_string).filter(|_| l["do"] == "entra") {
                let s = loop {
                    if let Ok(s) = std::fs::read_to_string(&p) && !s.is_empty() {
                        break s;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(200));
                };
                let j: serde_json::Value = serde_json::from_str(&s).expect("enlaces");
                l["enlace"] = j[l["cual"].as_str().unwrap_or("editar")].clone();
            }
            let r = h.state_mut().orden(&l);
            if let (Ok(v), Some(p)) = (&r, l.get("a").and_then(|v| v.as_str())) {
                std::fs::write(p, v.to_string()).expect("escribe");
            }
            println!("{}", match r { Ok(v) => v.to_string(), Err(e) => format!("ERROR {e}") });
            h.run_steps(3);
        } else if let Some(p) = l.get("shot").and_then(|v| v.as_str()) {
            h.run_steps(4);
            h.render().expect("dibuja").save(p).expect("png");
            println!("{p}");
        } else if let Some(e) = l.get("exporta").and_then(|v| v.as_str()) {
            let ctx = h.ctx.clone();
            let b = h.state_mut().exporta(&ctx, e, l.get("todo").is_some());
            println!("{e}: {:?} bytes", b.as_ref().map(Vec::len));
            if let (Some(b), Some(p)) = (b, l.get("a").and_then(|v| v.as_str())) {
                std::fs::write(p, b).expect("escribe");
            }
        } else if let Some(n) = l.get("wait").and_then(serde_json::Value::as_u64) {
            for _ in 0..n / 30 {
                h.step();
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
        } else if let Some((k, q)) = ["click", "dbl", "drag", "sujeta", "suelta", "right", "mueve"].iter().find_map(|k| l.get(*k).and_then(|v| v.as_array()).map(|q| (*k, q))) {
            let q: Vec<f32> = q.iter().filter_map(serde_json::Value::as_f64).map(|x| x as f32).collect();
            let (a, b) = (pos2(q[0], q[1]), pos2(q[q.len() - 2], q[q.len() - 1]));
            let button = if k == "right" { PointerButton::Secondary } else { PointerButton::Primary };
            if k == "dbl" {
                h.ctx.options_mut(|o| o.input_options.max_double_click_delay = 3.0);
            }
            evento(&mut h, Event::PointerMoved(a), m);
            if k == "suelta" {
                evento(&mut h, Event::PointerButton { pos: b, button, pressed: false, modifiers: m }, m);
                continue;
            }
            for _ in 0..match k { "dbl" => 2, "mueve" => 0, _ => 1 } {
                evento(&mut h, Event::PointerButton { pos: a, button, pressed: true, modifiers: m }, m);
                if q.len() > 2 {
                    // Más de dos puntos: se pasa por todos.
                    for w in q.chunks_exact(2).collect::<Vec<_>>().windows(2) {
                        let (u, w) = (pos2(w[0][0], w[0][1]), pos2(w[1][0], w[1][1]));
                        for i in 1..=8 {
                            evento(&mut h, Event::PointerMoved(u + (w - u) * (i as f32 / 8.0)), m);
                        }
                    }
                }
                if k != "sujeta" {
                    evento(&mut h, Event::PointerButton { pos: b, button, pressed: false, modifiers: m }, m);
                }
            }
            h.run_steps(3);
        } else if let Some(t) = l.get("text").and_then(|v| v.as_str()) {
            for c in t.chars() {
                evento(&mut h, Event::Text(c.to_string()), Modifiers::NONE);
            }
        } else if let Some(k) = l.get("key").and_then(|v| v.as_str()).and_then(egui::Key::from_name) {
            for pressed in [true, false] {
                evento(&mut h, Event::Key { key: k, physical_key: None, pressed, repeat: false, modifiers: m }, m);
            }
            h.run_steps(2);
        }
    }
}
