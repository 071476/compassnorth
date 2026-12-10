use anyhow::{Context, Result, bail};
use cn_terrain::TrackPoint;
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

/// Parses track points (`<trkpt>`) out of a GPX document.
pub fn parse_gpx(content: &str) -> Result<Vec<TrackPoint>> {
    let mut reader = Reader::from_str(content);
    reader.config_mut().trim_text(true);

    let mut points: Vec<TrackPoint> = Vec::new();
    let mut current: Option<TrackPoint> = None;
    let mut in_ele = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => match e.name().as_ref() {
                b"trkpt" => {
                    let lat = attr(&e, b"lat").context("<trkpt> without a valid lat")?;
                    let lon = attr(&e, b"lon").context("<trkpt> without a valid lon")?;
                    current = Some(TrackPoint {
                        lat,
                        lon,
                        ele_m: None,
                    });
                }
                b"ele" if current.is_some() => in_ele = true,
                _ => {}
            },
            Ok(Event::Empty(e)) => {
                // Self-closing <trkpt ... /> with no elevation.
                if e.name().as_ref() == b"trkpt" {
                    let lat = attr(&e, b"lat").context("<trkpt> without a valid lat")?;
                    let lon = attr(&e, b"lon").context("<trkpt> without a valid lon")?;
                    points.push(TrackPoint {
                        lat,
                        lon,
                        ele_m: None,
                    });
                }
            }
            Ok(Event::Text(t)) if in_ele => {
                let raw = std::str::from_utf8(t.as_ref())?;
                let ele: f64 = raw
                    .trim()
                    .parse()
                    .with_context(|| format!("bad <ele> value: {raw}"))?;
                if let Some(p) = current.as_mut() {
                    p.ele_m = Some(ele);
                }
            }
            Ok(Event::End(e)) => match e.name().as_ref() {
                b"trkpt" => {
                    if let Some(p) = current.take() {
                        points.push(p);
                    }
                }
                b"ele" => in_ele = false,
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(e) => bail!("malformed GPX: {e}"),
            _ => {}
        }
    }

    Ok(points)
}

fn attr(e: &BytesStart, name: &[u8]) -> Result<f64> {
    for a in e.attributes() {
        let a = a?;
        if a.key.as_ref() == name {
            let raw = std::str::from_utf8(&a.value)?;
            return raw
                .trim()
                .parse()
                .with_context(|| format!("bad attribute value: {raw}"));
        }
    }
    bail!("missing attribute")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0"?>
<gpx version="1.1" creator="compassnorth-test">
  <trk><name>Test</name><trkseg>
    <trkpt lat="40.0" lon="-105.0"><ele>1600.0</ele></trkpt>
    <trkpt lat="40.01" lon="-105.0"><ele>1650.0</ele></trkpt>
    <trkpt lat="40.02" lon="-105.0"/>
  </trkseg></trk>
</gpx>"#;

    #[test]
    fn parses_track_points_with_elevation() {
        let points = parse_gpx(SAMPLE).unwrap();
        assert_eq!(points.len(), 3);
        assert_eq!(points[0].lat, 40.0);
        assert_eq!(points[0].ele_m, Some(1600.0));
        assert_eq!(points[2].ele_m, None);
    }

    #[test]
    fn malformed_xml_is_an_error() {
        assert!(parse_gpx("<gpx><trk><ele").is_err());
    }

    #[test]
    fn bad_elevation_is_an_error() {
        let gpx = r#"<gpx><trkpt lat="40.0" lon="-105.0"><ele>high</ele></trkpt></gpx>"#;
        assert!(parse_gpx(gpx).is_err());
    }
}
