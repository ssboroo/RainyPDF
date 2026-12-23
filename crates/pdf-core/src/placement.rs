// Coordinates here are upright points from the visible page's lower left.
use crate::Result;
use lopdf::{Document, Object, ObjectId, Stream, content::{Content, Operation}, dictionary};

fn inherited<'a>(doc: &'a Document, mut id: ObjectId, key: &[u8]) -> Option<&'a Object> {
    for _ in 0..64 {
        let dict = doc.get_object(id).ok()?.as_dict().ok()?;
        if let Ok(value) = dict.get(key) {
            return Some(doc.dereference(value).ok()?.1);
        }
        id = dict.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}

pub(crate) fn geometry(doc: &Document, id: ObjectId) -> (f32, f32, [f32; 6]) {
    let bounds = |key: &[u8]| -> Option<[f32; 4]> {
        let array = inherited(doc,id,key)?.as_array().ok()?;
        let n = |i:usize| match doc.dereference(array.get(i)?).ok()?.1 {
            Object::Real(v) => Some(*v as f32),
            Object::Integer(v) => Some(*v as f32),
            _ => None,
        };
        let (a,b,c,d) = (n(0)?,n(1)?,n(2)?,n(3)?);
        Some([a.min(c),b.min(d),a.max(c),b.max(d)])
    };
    let [mut l,mut b,mut r,mut t] = bounds(b"MediaBox").unwrap_or([0.,0.,612.,792.]);
    if let Some([x,y,u,v]) = bounds(b"CropBox") {
        let crop = (l.max(x),b.max(y),r.min(u),t.min(v));
        if crop.2 > crop.0 && crop.3 > crop.1 { (l,b,r,t) = crop; }
    }
    let (w,h) = (r-l,t-b);
    match inherited(doc,id,b"Rotate").and_then(|v| v.as_i64().ok()).unwrap_or(0).rem_euclid(360) {
        90 => (h,w,[0.,1.,-1.,0.,r,b]),
        180 => (w,h,[-1.,0.,0.,-1.,r,t]),
        270 => (h,w,[0.,-1.,1.,0.,l,t]),
        _ => (w,h,[1.,0.,0.,1.,l,b]),
    }
}

pub fn size(doc: &Document, id: ObjectId) -> (f32,f32) {
    let (w,h,_) = geometry(doc,id);
    (w,h)
}

pub fn rect(doc: &Document, id: ObjectId, x:f32, y:f32, w:f32, h:f32) -> Vec<Object> {
    let (_,_,[a,b,c,d,e,f]) = geometry(doc,id);
    let (u,v) = (a*x+c*y+e,b*x+d*y+f);
    let (s,t) = (u+a*w+c*h,v+b*w+d*h);
    vec![u.min(s).into(),v.min(t).into(),u.max(s).into(),v.max(t).into()]
}

pub fn new_layer() -> Content<Vec<Operation>> {
    Content { operations: Vec::new() }
}

// Preserve the original streams, including compressed data and inline images.
// Save state BEFORE the document's cm/clip operations and restore it before drawing.
pub fn append(doc: &mut Document, id: ObjectId, bytes: Vec<u8>) -> Result<()> {
    let matrix = geometry(doc,id).2;
    let old = doc.get_page_contents(id);
    let mut streams = Vec::<Object>::new();
    let mut data = Vec::new();
    if !old.is_empty() {
        streams.push(doc.add_object(Stream::new(dictionary!{}, b"q\n".to_vec())).into());
        streams.extend(old.into_iter().map(Object::Reference));
        data.extend_from_slice(b"\nn Q\n");
    }
    data.extend_from_slice(b"q\n");
    data.extend(Content { operations: vec![Operation::new("cm",
        matrix.into_iter().map(Object::from).collect())] }.encode()?);
    data.push(b'\n');
    data.extend(bytes);
    data.extend_from_slice(b"\nQ\n");
    streams.push(doc.add_object(Stream::new(dictionary!{},data)).into());
    doc.get_object_mut(id)?.as_dict_mut()?.set("Contents",Object::Array(streams));
    Ok(())
}
