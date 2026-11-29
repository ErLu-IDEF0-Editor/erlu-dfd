use crate::*;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub const DISPLAY_FONT: &[u8] = include_bytes!("../../../assets/fonts/ErluDisplay.ttf");
pub const CJK_FONT: &[u8] = include_bytes!("../../../assets/fonts/NotoSansSC.ttf");
pub const HANGUL_FONT: &[u8] = include_bytes!("../../../assets/fonts/ErluHangul.ttf");
pub const FONT: &[u8] = include_bytes!("../../../assets/fonts/DejaVuSans.ttf");
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Primitive {
    Rect {
        min: Point,
        max: Point,
        stroke: String,
        fill: String,
        width: f64,
        radius: f64,
        dashed: bool,
    },
    Line {
        points: Vec<Point>,
        color: String,
        width: f64,
        dashed: bool,
    },
    Text {
        pos: Point,
        text: String,
        size: f64,
        color: String,
        center: bool,
        right: bool,
    },
    Circle {
        pos: Point,
        radius: f64,
        color: String,
        fill: String,
    },
}
#[derive(Clone, Debug)]
pub struct Scene {
    pub size: Point,
    pub primitives: Vec<Primitive>,
}
pub fn project(p: Point, a: Point, b: Point) -> Point {
    let v = b - a;
    let n = v.x * v.x + v.y * v.y;
    let t = if n < 1e-10 {
        0.
    } else {
        ((p.x - a.x) * v.x + (p.y - a.y) * v.y) / n
    }
    .clamp(0., 1.);
    Point::new(a.x + v.x * t, a.y + v.y * t)
}
pub fn nearest_on_path(p: Point, path: &[Point]) -> Option<(Point, usize, f64)> {
    path.windows(2)
        .enumerate()
        .map(|(i, w)| {
            let q = project(p, w[0], w[1]);
            (q, i, q.distance(p))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
}
fn simplify(path: Vec<Point>) -> Vec<Point> {
    let mut out: Vec<Point> = vec![];
    for p in path {
        if out.last().is_some_and(|q| q.distance(p) < 1e-6) {
            continue;
        }
        if out.len() > 1 {
            let a = out[out.len() - 2];
            let b = out[out.len() - 1];
            if ((b.x - a.x) * (p.y - b.y) - (b.y - a.y) * (p.x - b.x)).abs() < 1e-8
                && ((b.x - a.x) * (p.x - b.x) + (b.y - a.y) * (p.y - b.y)) >= 0.
            {
                out.pop();
            }
        }
        out.push(p);
    }
    out
}
fn blocked(a: Point, b: Point, obs: &[(Point, Point)]) -> bool {
    obs.iter().any(|(lo, hi)| {
        if (a.x - b.x).abs() < 1e-7 {
            a.x > lo.x && a.x < hi.x && a.y.max(b.y) > lo.y && a.y.min(b.y) < hi.y
        } else {
            a.y > lo.y && a.y < hi.y && a.x.max(b.x) > lo.x && a.x.min(b.x) < hi.x
        }
    })
}
pub(crate) fn manhattan(start: Point, end: Point, obs: &[(Point, Point)]) -> Vec<Point> {
    let mut xs = vec![start.x, end.x];
    let mut ys = vec![start.y, end.y];
    for (lo, hi) in obs {
        xs.extend([lo.x, hi.x]);
        ys.extend([lo.y, hi.y]);
    }
    xs.sort_by(f64::total_cmp);
    ys.sort_by(f64::total_cmp);
    xs.dedup();
    ys.dedup();
    let w = xs.len();
    let n = w * ys.len();
    let index = |p: Point| {
        ys.iter().position(|y| *y == p.y).unwrap() * w + xs.iter().position(|x| *x == p.x).unwrap()
    };
    let at = |i: usize| Point::new(xs[i % w], ys[i / w]);
    let s = index(start);
    let target = index(end);
    let mut costs = vec![u64::MAX; n * 3];
    let mut prev = vec![None; n * 3];
    let mut queue = BinaryHeap::new();
    costs[s * 3] = 0;
    queue.push(Reverse((0u64, s * 3)));
    let mut finish = None;
    while let Some(Reverse((cost, state))) = queue.pop() {
        if cost != costs[state] {
            continue;
        }
        let node = state / 3;
        let dir = state % 3;
        if node == target {
            finish = Some(state);
            break;
        }
        let x = node % w;
        let y = node / w;
        let neighbors = [
            (x.checked_sub(1).map(|_| node - 1), 1),
            (if x + 1 < w { Some(node + 1) } else { None }, 1),
            (y.checked_sub(1).map(|_| node - w), 2),
            (if node + w < n { Some(node + w) } else { None }, 2),
        ];
        for (next, nd) in neighbors {
            let Some(next) = next else { continue };
            let a = at(node);
            let b = at(next);
            if blocked(a, b, obs) {
                continue;
            }
            let next_state = next * 3 + nd;
            let nc = cost
                + (a.distance(b) * 1000.) as u64
                + if dir != 0 && dir != nd { 6000 } else { 0 };
            if nc < costs[next_state] {
                costs[next_state] = nc;
                prev[next_state] = Some(state);
                queue.push(Reverse((nc, next_state)));
            }
        }
    }
    if let Some(mut state) = finish {
        let mut path = vec![];
        loop {
            path.push(at(state / 3));
            if let Some(p) = prev[state] {
                state = p;
            } else {
                break;
            }
        }
        path.reverse();
        return simplify(path);
    }
    vec![start, Point::new(end.x, start.y), end]
}
pub fn label_position(path: &[Point], offset: Point) -> Point {
    if path.is_empty() {
        return offset;
    }
    let index = path
        .windows(2)
        .enumerate()
        .max_by(|(_, a), (_, b)| a[0].distance(a[1]).total_cmp(&b[0].distance(b[1])))
        .map(|(i, _)| i)
        .unwrap_or(0);
    let b = path.get(index + 1).copied().unwrap_or(path[index]);
    Point::new((path[index].x + b.x) / 2., (path[index].y + b.y) / 2. - 2.) + offset
}
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
pub fn scene_svg(scene: Scene, center: Point) -> String {
    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}mm" height="{}mm" viewBox="{} {} {} {}">"#,
        scene.size.x,
        scene.size.y,
        center.x - scene.size.x / 2.,
        center.y - scene.size.y / 2.,
        scene.size.x,
        scene.size.y
    );
    for p in scene.primitives {
        out.push_str(&match p{Primitive::Rect{min,max,stroke,fill,width,radius,dashed}=>format!(r#"<rect rx="{radius}" stroke-dasharray="{}" x="{}" y="{}" width="{}" height="{}" stroke="{stroke}" fill="{fill}" stroke-width="{width}"/>"#,if dashed{"2 1.2"}else{"none"},min.x,min.y,max.x-min.x,max.y-min.y),Primitive::Line{points,color,width,dashed}=>format!(r#"<polyline stroke-dasharray="{}" points="{}" stroke="{color}" fill="none" stroke-width="{width}"/>"#,if dashed{"2 1.2"}else{"none"},points.iter().map(|p|format!("{},{}",p.x,p.y)).collect::<Vec<_>>().join(" ")),Primitive::Circle{pos,radius,color,fill}=>format!(r#"<circle cx="{}" cy="{}" r="{radius}" stroke="{color}" fill="{fill}" stroke-width="0.3"/>"#,pos.x,pos.y),Primitive::Text{pos,text,size,color,center,right}=>format!(r#"<text x="{}" y="{}" font-family="DejaVu Sans" font-size="{size}" fill="{color}" text-anchor="{}" dominant-baseline="middle">{}</text>"#,pos.x,pos.y,if right{"end"}else if center{"middle"}else{"start"},esc(&text))});
    }
    out.push_str("</svg>");
    out
}
pub fn pdf_pages(pages_data: impl IntoIterator<Item = (String, Point)>) -> crate::Result<Vec<u8>> {
    // PDF backend is shared by native and wasm; no system font or filesystem lookup.
    let mut options = svg2pdf::usvg::Options::default();
    options.fontdb_mut().load_font_data(FONT.to_vec());
    options.fontdb_mut().load_font_data(CJK_FONT.to_vec());
    options.fontdb_mut().load_font_data(HANGUL_FONT.to_vec());
    let mut pdf = pdf_writer::Pdf::new();
    let catalog = pdf_writer::Ref::new(1);
    let pages = pdf_writer::Ref::new(2);
    let mut next = 3;
    let mut kids = vec![];
    for (xml, size) in pages_data {
        let tree = svg2pdf::usvg::Tree::from_str(&xml, &options)
            .map_err(|e| error("export_failed", e.to_string()))?;
        let (chunk, root) = svg2pdf::to_chunk(&tree, svg2pdf::ConversionOptions::default())
            .map_err(|e| error("export_failed", e.to_string()))?;
        let mut map = std::collections::HashMap::new();
        let mut allocate = |r| {
            *map.entry(r).or_insert_with(|| {
                let n = pdf_writer::Ref::new(next);
                next += 1;
                n
            })
        };
        let xobject = allocate(root);
        let chunk = chunk.renumber(&mut allocate);
        pdf.extend(&chunk);
        let page_id = pdf_writer::Ref::new(next);
        let content_id = pdf_writer::Ref::new(next + 1);
        next += 2;
        kids.push(page_id);
        let w = (size.x * 72. / 25.4) as f32;
        let h = (size.y * 72. / 25.4) as f32;
        {
            let mut page = pdf.page(page_id);
            page.parent(pages)
                .media_box(pdf_writer::Rect::new(0., 0., w, h))
                .contents(content_id);
            page.resources()
                .x_objects()
                .pair(pdf_writer::Name(b"Diagram"), xobject);
        }
        let mut content = pdf_writer::Content::new();
        content.save_state();
        content.transform([w, 0., 0., h, 0., 0.]);
        content.x_object(pdf_writer::Name(b"Diagram"));
        content.restore_state();
        pdf.stream(content_id, &content.finish());
    }
    pdf.catalog(catalog).pages(pages);
    pdf.pages(pages)
        .kids(kids.iter().copied())
        .count(kids.len() as i32);
    Ok(pdf.finish())
}
