use engine::{
    layout::Rect,
    paint::{Command, List},
};
pub fn encode(frame: &List) -> Vec<u8> {
    let mut data = Vec::new();
    for v in [
        frame.width.to_bits(),
        frame.height.to_bits(),
        frame.commands.len() as u32,
    ] {
        data.extend(v.to_le_bytes());
    }
    for c in &frame.commands {
        for f in [
            c.rect.x,
            c.rect.y,
            c.rect.width,
            c.rect.height,
            c.border,
            c.size,
        ] {
            data.extend(f.to_le_bytes());
        }
        for n in [c.action,c.color, c.fill.unwrap_or(u32::MAX), c.text.len() as u32] {
            data.extend(n.to_le_bytes());
        }
        data.extend(c.text.as_bytes());
    }
    data
}
pub fn decode(mut data: &[u8], width: f32) -> Option<List> {
    fn number(data: &mut &[u8]) -> Option<u32> {
        let (a, b) = data.split_at_checked(4)?;
        *data = b;
        Some(u32::from_le_bytes(a.try_into().ok()?))
    }
    fn scalar(data: &mut &[u8], max: f32) -> Option<f32> {
        let v = f32::from_bits(number(data)?);
        (0. ..=max).contains(&v).then_some(v)
    }
    if scalar(&mut data, 16384.)? != width || width < 1. {
        return None;
    }
    let height = scalar(&mut data, 1_000_000.)?;
    let count = number(&mut data)?;
    if count > 4096 {
        return None;
    }
    let mut commands = Vec::new();
    for _ in 0..count {
        let rect = Rect {
            x: scalar(&mut data, 1_000_000.)?,
            y: scalar(&mut data, 1_000_000.)?,
            width: scalar(&mut data, 1_000_000.)?,
            height: scalar(&mut data, 1_000_000.)?,
        };
        let border = scalar(&mut data, 64.)?;
        let size = scalar(&mut data, 512.)?;
        let action=number(&mut data)?;
        let color = number(&mut data)?;
        let fill = number(&mut data)?;
        if color > 0xffffff
            || (fill != u32::MAX && fill > 0xffffff)
            || rect.y + rect.height > height + 0.1
        {
            return None;
        }
        let length = number(&mut data)? as usize;
        let (text, rest) = data.split_at_checked(length)?;
        data = rest;
        commands.push(Command {
            rect,
            action,
            color,
            fill: (fill != u32::MAX).then_some(fill),
            border,
            size,
            text: std::str::from_utf8(text).ok()?.into(),
        });
    }
    data.is_empty().then_some(List {
        width,
        height,
        commands,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_wire() {
        let d = engine::parse(include_str!("../../../tests/fixtures/paint.html")).unwrap();
        let list = engine::paint::build(&d, 410.).unwrap();
        let bytes = encode(&list);
        assert_eq!(decode(&bytes, 410.), Some(list));
        assert!(decode(&bytes, 411.).is_none());
        for n in 0..bytes.len() {
            assert!(decode(&bytes[..n], 410.).is_none());
        }
        let mut bad = bytes;
        bad[12..16].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(decode(&bad, 410.).is_none());
    }
}
