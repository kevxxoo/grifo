//! Iconos de trazo en una rejilla de 24 (al estilo de los iconos de línea de Glint).
//! Se dibujan con el pintor: ningún glifo de fuente que pueda salir roto.
use eframe::egui::{self, pos2, Color32, Pos2, Rect, Shape, Stroke};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Activity, Filter, Apps, Globe, List, Ban, Bars, Gauge, Chart, Clock, Gear, Download,
    Search, Close, Plus, ChevronRight, ChevronDown, ChevronUp, ArrowLeft, ArrowRight, Monitor, Check, Trash,
    Edit, Eye, EyeOff, Folder, Copy, Shield, Bolt, Info, Calendar, Palette, Bell, Power,
    Database, Heart, Lan, Pause, Play, Command, Up, Down, Sun, Moon, Grip, Dots, Refresh, Warning, AppWindow, Gift,
}

pub fn paint(p: &egui::Painter, rect: Rect, ic: Icon, color: Color32) {
    let w = rect.width().min(rect.height());
    let o = rect.center() - egui::vec2(w / 2.0, w / 2.0);
    let k = w / 24.0;
    let pt = |x: f32, y: f32| -> Pos2 { pos2(o.x + x * k, o.y + y * k) };
    let st = Stroke::new((1.6_f32 * (w / 16.0)).clamp(1.2, 2.2), color);
    let line = |pts: &[(f32, f32)]| { p.add(Shape::line(pts.iter().map(|(x, y)| pt(*x, *y)).collect(), st)); };
    let closed = |pts: &[(f32, f32)]| { p.add(Shape::closed_line(pts.iter().map(|(x, y)| pt(*x, *y)).collect(), st)); };
    let circle = |x: f32, y: f32, rad: f32| { p.circle_stroke(pt(x, y), rad * k, st); };
    let dot = |x: f32, y: f32, rad: f32| { p.circle_filled(pt(x, y), rad * k, color); };
    let rrect = |x0: f32, y0: f32, x1: f32, y1: f32, rad: f32| { p.rect_stroke(Rect::from_min_max(pt(x0, y0), pt(x1, y1)), rad * k, st); };
    let arc = |cx: f32, cy: f32, rad: f32, a0: f32, a1: f32| {
        let n = 18; let pts: Vec<Pos2> = (0..=n).map(|i| { let a = a0 + (a1 - a0) * i as f32 / n as f32; pt(cx + rad * a.cos(), cy + rad * a.sin()) }).collect();
        p.add(Shape::line(pts, st));
    };
    use std::f32::consts::PI;
    match ic {
        Icon::Activity => line(&[(2., 12.), (6., 12.), (9., 4.), (15., 20.), (18., 12.), (22., 12.)]),
        Icon::Filter => closed(&[(3., 4.), (21., 4.), (14., 12.5), (14., 19.), (10., 21.), (10., 12.5)]),
        Icon::Apps => { rrect(3., 3., 10.5, 10.5, 1.5); rrect(13.5, 3., 21., 10.5, 1.5); rrect(3., 13.5, 10.5, 21., 1.5); rrect(13.5, 13.5, 21., 21., 1.5); }
        Icon::Globe => { circle(12., 12., 9.); line(&[(3., 12.), (21., 12.)]); arc(12., 12., 9., -PI / 2., PI / 2.); p.add(Shape::ellipse_stroke(pt(12., 12.), egui::vec2(4.2 * k, 9. * k), st)); }
        Icon::List => { for y in [6., 12., 18.] { dot(4., y, 1.2); line(&[(8., y), (21., y)]); } }
        Icon::Ban => { circle(12., 12., 9.); line(&[(5.6, 5.6), (18.4, 18.4)]); }
        Icon::Bars => { line(&[(6., 20.), (6., 14.)]); line(&[(12., 20.), (12., 9.)]); line(&[(18., 20.), (18., 4.)]); }
        Icon::Gauge => { arc(12., 14., 9., PI * 0.85, PI * 2.15); line(&[(12., 14.), (16., 9.)]); dot(12., 14., 1.4); }
        Icon::Chart => { line(&[(3., 3.), (3., 21.), (21., 21.)]); line(&[(7., 16.), (11., 11.), (14., 14.), (20., 7.)]); }
        Icon::Clock => { circle(12., 12., 9.); line(&[(12., 7.), (12., 12.), (15.5, 14.)]); }
        Icon::Gear => { circle(12., 12., 3.); for i in 0..8 { let a = i as f32 * PI / 4.; line(&[(12. + 6.2 * a.cos(), 12. + 6.2 * a.sin()), (12. + 9. * a.cos(), 12. + 9. * a.sin())]); } circle(12., 12., 6.2); }
        Icon::Download => { line(&[(12., 3.), (12., 15.)]); line(&[(7., 10.), (12., 15.), (17., 10.)]); line(&[(4., 17.), (4., 20.), (20., 20.), (20., 17.)]); }
        Icon::Search => { circle(11., 11., 7.); line(&[(16., 16.), (21., 21.)]); }
        Icon::Close => { line(&[(6., 6.), (18., 18.)]); line(&[(18., 6.), (6., 18.)]); }
        Icon::Plus => { line(&[(12., 5.), (12., 19.)]); line(&[(5., 12.), (19., 12.)]); }
        Icon::ChevronRight => line(&[(9., 6.), (15., 12.), (9., 18.)]),
        Icon::ChevronDown => line(&[(6., 9.), (12., 15.), (18., 9.)]),
        Icon::ChevronUp => line(&[(6., 15.), (12., 9.), (18., 15.)]),
        Icon::ArrowLeft => { line(&[(19., 12.), (5., 12.)]); line(&[(11., 6.), (5., 12.), (11., 18.)]); }
        Icon::ArrowRight => { line(&[(5., 12.), (19., 12.)]); line(&[(13., 6.), (19., 12.), (13., 18.)]); }
        Icon::Up => { line(&[(12., 19.), (12., 5.)]); line(&[(6., 11.), (12., 5.), (18., 11.)]); }
        Icon::Down => { line(&[(12., 5.), (12., 19.)]); line(&[(6., 13.), (12., 19.), (18., 13.)]); }
        Icon::Monitor => { rrect(2., 3., 22., 16., 2.); line(&[(8., 21.), (16., 21.)]); line(&[(12., 16.), (12., 21.)]); }
        Icon::Check => line(&[(5., 12.5), (10., 17.5), (19., 7.)]),
        Icon::Trash => { line(&[(3., 6.), (21., 6.)]); line(&[(8., 6.), (8., 3.5), (16., 3.5), (16., 6.)]); closed(&[(5.5, 6.), (18.5, 6.), (17.5, 21.), (6.5, 21.)]); }
        Icon::Edit => { closed(&[(16.5, 3.5), (20.5, 7.5), (8., 20.), (3.5, 20.5), (4., 16.)]); }
        Icon::Eye => { p.add(Shape::ellipse_stroke(pt(12., 12.), egui::vec2(10. * k, 6.5 * k), st)); circle(12., 12., 3.); }
        Icon::EyeOff => { p.add(Shape::ellipse_stroke(pt(12., 12.), egui::vec2(10. * k, 6.5 * k), st)); line(&[(3., 3.), (21., 21.)]); }
        Icon::Folder => closed(&[(3., 6.), (9., 6.), (11., 8.), (21., 8.), (21., 19.), (3., 19.)]),
        Icon::Copy => { rrect(8., 8., 21., 21., 2.); line(&[(5., 16.), (3.5, 16.), (3.5, 3.5), (16., 3.5), (16., 5.)]); }
        Icon::Shield => closed(&[(12., 2.5), (20., 5.5), (19.5, 12.), (12., 21.5), (4.5, 12.), (4., 5.5)]),
        Icon::Bolt => closed(&[(13., 2.), (4., 14.), (12., 14.), (11., 22.), (20., 10.), (12., 10.)]),
        Icon::Info => { circle(12., 12., 9.); line(&[(12., 11.), (12., 16.5)]); dot(12., 7.8, 1.2); }
        Icon::Warning => { closed(&[(12., 3.), (22., 20.5), (2., 20.5)]); line(&[(12., 9.5), (12., 14.)]); dot(12., 17.3, 1.1); }
        Icon::Calendar => { rrect(3., 5., 21., 21., 2.); line(&[(3., 10.), (21., 10.)]); line(&[(8., 3.), (8., 7.)]); line(&[(16., 3.), (16., 7.)]); }
        Icon::Palette => { circle(12., 12., 9.); dot(8., 10., 1.4); dot(12., 7.5, 1.4); dot(16., 10., 1.4); dot(15., 15., 1.4); }
        Icon::Bell => { line(&[(6., 17.), (6., 10.)]); arc(12., 10., 6., PI, PI * 2.); line(&[(18., 10.), (18., 17.)]); line(&[(4., 17.), (20., 17.)]); line(&[(10., 20.5), (14., 20.5)]); }
        Icon::Power => { arc(12., 13., 8., -PI * 0.3, PI * 1.3); line(&[(12., 3.), (12., 12.)]); }
        Icon::Database => { p.add(Shape::ellipse_stroke(pt(12., 5.5), egui::vec2(8. * k, 2.8 * k), st)); line(&[(4., 5.5), (4., 18.5)]); line(&[(20., 5.5), (20., 18.5)]); arc(12., 18.5, 8., 0., PI); arc(12., 12., 8., 0., PI); }
        Icon::Heart => closed(&[(12., 20.), (4., 12.5), (3., 8.5), (5., 5.), (9., 4.5), (12., 7.5), (15., 4.5), (19., 5.), (21., 8.5), (20., 12.5)]),
        Icon::Lan => { rrect(9., 2.5, 15., 7.5, 1.); rrect(2.5, 16.5, 8.5, 21.5, 1.); rrect(15.5, 16.5, 21.5, 21.5, 1.); line(&[(12., 7.5), (12., 12.)]); line(&[(5.5, 16.5), (5.5, 12.), (18.5, 12.), (18.5, 16.5)]); }
        Icon::Pause => { line(&[(9., 5.), (9., 19.)]); line(&[(15., 5.), (15., 19.)]); }
        Icon::Play => closed(&[(7., 4.5), (19., 12.), (7., 19.5)]),
        Icon::Command => { rrect(3., 3., 21., 21., 4.); line(&[(8., 9.), (11., 12.), (8., 15.)]); line(&[(13., 15.), (16.5, 15.)]); }
        Icon::Sun => { circle(12., 12., 4.); for i in 0..8 { let a = i as f32 * PI / 4.; line(&[(12. + 6.5 * a.cos(), 12. + 6.5 * a.sin()), (12. + 9. * a.cos(), 12. + 9. * a.sin())]); } }
        Icon::Moon => { arc(12., 12., 8.5, PI * 0.35, PI * 1.85); arc(16.5, 8., 6.5, PI * 0.6, PI * 1.25); }
        Icon::Grip => { for y in [7., 12., 17.] { dot(9., y, 1.3); dot(15., y, 1.3); } }
        Icon::Dots => { for x in [6., 12., 18.] { dot(x, 12., 1.5); } }
        Icon::AppWindow => { rrect(2.5, 4., 21.5, 20., 2.5); line(&[(2.5, 9.), (21.5, 9.)]); dot(6., 6.5, 0.9); dot(9., 6.5, 0.9); }
        Icon::Gift => { rrect(3., 8., 21., 12., 1.); rrect(4.5, 12., 19.5, 21., 1.); line(&[(12., 8.), (12., 21.)]); arc(9.5, 6., 2.5, PI * 0.2, PI * 1.6); arc(14.5, 6., 2.5, -PI * 0.6, PI * 0.8); }
        Icon::Refresh => { arc(12., 12., 8., -PI * 0.1, PI * 1.5); line(&[(16., 4.5), (20.5, 4.5), (20.5, 9.)]); }
    }
}

/// Reserva un hueco y dibuja el icono.
pub fn icon(ui: &mut egui::Ui, ic: Icon, size: f32, color: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    paint(ui.painter(), rect, ic, color);
    resp
}
