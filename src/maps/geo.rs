use std::f64::consts::PI;

/// A place on the globe in degrees: latitude north, longitude east.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LatLon {
    pub lat: f64,
    pub lon: f64,
}

impl LatLon {
    /// Fails past 90° of latitude or 180° of longitude.
    pub fn new(lat: f64, lon: f64) -> Self {
        assert!(
            (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon),
            "no place at {lat}, {lon}"
        );
        Self { lat, lon }
    }
}

/// Web Mercator's last latitude, where its square world ends.
pub const MAX_LAT: f64 = 85.051_128_78;

/// A place on Web Mercator's unit square: x east from 180° west, y south from the top.
pub fn project(at: LatLon) -> (f64, f64) {
    let phi = at.lat.clamp(-MAX_LAT, MAX_LAT).to_radians();
    let y = (1.0 - (phi.tan() + 1.0 / phi.cos()).ln() / PI) / 2.0;
    ((at.lon + 180.0) / 360.0, y)
}

/// The place at a point of the unit square; x wraps around the globe.
pub fn unproject((x, y): (f64, f64)) -> LatLon {
    let lat = (PI * (1.0 - 2.0 * y.clamp(0.0, 1.0))).sinh().atan();
    LatLon::new(lat.to_degrees(), x.rem_euclid(1.0) * 360.0 - 180.0)
}

/// A tile of the world at zoom `z`: `x` east and `y` south, each from 0 to 2^z − 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Tile {
    pub z: u8,
    pub x: u32,
    pub y: u32,
}

/// A tile laid in a view: its column before it wraps around the globe, and its box in whole view pixels, so neighbors meet without a seam.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Laid {
    pub tile: Tile,
    pub column: i64,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Where a map looks: the place at its center, and its zoom, 0 for the world in one tile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapViewport {
    pub center: LatLon,
    pub zoom: f64,
}

impl MapViewport {
    /// The farthest out and the nearest in a map zooms.
    pub const ZOOMS: (f64, f64) = (0.0, 19.0);

    pub fn new(center: LatLon, zoom: f64) -> Self {
        let (least, most) = Self::ZOOMS;
        assert!(
            (least..=most).contains(&zoom),
            "zoom {zoom} past {least} to {most}"
        );
        Self { center, zoom }
    }

    /// The world's side in view pixels.
    fn world(&self, tile: f32) -> f64 {
        f64::from(tile) * self.zoom.exp2()
    }

    /// The center in world pixels.
    fn middle(&self, tile: f32) -> (f64, f64) {
        let (x, y) = project(self.center);
        let side = self.world(tile);
        (x * side, y * side)
    }

    /// Updates center (clamped to `±MAX_LAT`, wrapped to `[-180, 180]`) and zoom (clamped to `ZOOMS`).
    pub fn set_center_zoom(&mut self, center: LatLon, zoom: f64) {
        let (least, most) = Self::ZOOMS;
        let lat = if center.lat.is_finite() {
            center.lat.clamp(-MAX_LAT, MAX_LAT)
        } else {
            self.center.lat
        };
        let lon = if center.lon.is_finite() {
            ((center.lon + 180.0).rem_euclid(360.0)) - 180.0
        } else {
            self.center.lon
        };
        let z = if zoom.is_finite() {
            zoom.clamp(least, most)
        } else {
            self.zoom
        };
        self.center = LatLon::new(lat, lon);
        self.zoom = z;
    }

    /// A place in view pixels from the view's top left: of the globe's copies, the one nearest the center.
    pub fn to_view(self, at: LatLon, (w, h): (f32, f32), tile: f32) -> (f32, f32) {
        let side = self.world(tile);
        let (cx, cy) = self.middle(tile);
        let (x, y) = project(at);
        let across = (x * side - cx + side / 2.0).rem_euclid(side) - side / 2.0;
        (
            (across + f64::from(w) / 2.0) as f32,
            (y * side - cy + f64::from(h) / 2.0) as f32,
        )
    }

    /// The place at a view point.
    pub fn to_geo(self, (x, y): (f32, f32), (w, h): (f32, f32), tile: f32) -> LatLon {
        let side = self.world(tile);
        let (cx, cy) = self.middle(tile);
        unproject((
            (cx + f64::from(x) - f64::from(w) / 2.0) / side,
            (cy + f64::from(y) - f64::from(h) / 2.0) / side,
        ))
    }

    /// Moved so the map slides by a view distance.
    pub fn panned(self, (dx, dy): (f32, f32), size: (f32, f32), tile: f32) -> Self {
        let (cx, cy) = self.middle(tile);
        self.centered((cx - f64::from(dx), cy - f64::from(dy)), size, tile)
    }

    /// Zoomed by `levels` about a view point, whose place stays under it; held inside the zooms.
    pub fn zoomed(self, levels: f64, about: (f32, f32), size: (f32, f32), tile: f32) -> Self {
        let (least, most) = Self::ZOOMS;
        let (x, y) = project(self.to_geo(about, size, tile));
        let next = Self {
            zoom: (self.zoom + levels).clamp(least, most),
            ..self
        };
        let side = next.world(tile);
        let (w, h) = size;
        next.centered(
            (
                x * side - (f64::from(about.0) - f64::from(w) / 2.0),
                y * side - (f64::from(about.1) - f64::from(h) / 2.0),
            ),
            size,
            tile,
        )
    }

    /// Centered on a world pixel; a world as tall as the view or taller keeps the view filled.
    fn centered(self, (x, y): (f64, f64), (_, h): (f32, f32), tile: f32) -> Self {
        let side = self.world(tile);
        let half = f64::from(h) / 2.0;
        let y = if side >= f64::from(h) {
            y.clamp(half, side - half)
        } else {
            side / 2.0
        };
        Self {
            center: unproject((x / side, y / side)),
            ..self
        }
    }

    /// Places along a line or ring in view pixels, each wrap around the globe undone against the place before, the first place the copy nearest the center.
    pub(crate) fn run(self, places: &[LatLon], size: (f32, f32), tile: f32) -> Vec<(f32, f32)> {
        let Some(first) = places.first() else {
            return Vec::new();
        };
        let side = self.world(tile);
        let (start, _) = self.to_view(*first, size, tile);
        let (cy, begin) = (self.middle(tile).1, project(*first).0);
        let mut last = begin;
        places
            .iter()
            .map(|place| {
                let (x, y) = project(*place);
                let x = x + (last - x + 0.5).floor();
                last = x;
                (
                    start + ((x - begin) * side) as f32,
                    (y * side - cy + f64::from(size.1) / 2.0) as f32,
                )
            })
            .collect()
    }

    /// The shifts by whole worlds that bring a span of view x, from `least` to `most`, into a view `w` wide.
    pub(crate) fn copies(self, (least, most): (f32, f32), w: f32, tile: f32) -> Vec<f32> {
        let side = self.world(tile) as f32;
        let first = (-most / side).ceil() as i64;
        let last = ((w - least) / side).floor() as i64;
        (first..=last).map(|shift| shift as f32 * side).collect()
    }

    /// Shows `places` whole and centered, `margin` view pixels clear of each side, never farther out than now; places at one spot bring it two levels nearer.
    pub(crate) fn fitting(
        self,
        places: &[LatLon],
        size: (f32, f32),
        tile: f32,
        margin: f32,
    ) -> Self {
        let unit = MapViewport { zoom: 0.0, ..self };
        let run = unit.run(places, (0.0, 0.0), tile);
        let span = |pick: fn(&(f32, f32)) -> f32| {
            let values = run.iter().map(pick);
            let least = values.clone().fold(f32::INFINITY, f32::min);
            (least, values.fold(f32::NEG_INFINITY, f32::max))
        };
        let ((left, right), (top, bottom)) = (span(|point| point.0), span(|point| point.1));
        let (w, h) = (right - left, bottom - top);
        let room = (
            (size.0 - margin * 2.0).max(1.0),
            (size.1 - margin * 2.0).max(1.0),
        );
        let (least, most) = Self::ZOOMS;
        let zoom = if w <= 0.0 && h <= 0.0 {
            self.zoom + 2.0
        } else {
            f64::from((room.0 / w.max(f32::EPSILON)).min(room.1 / h.max(f32::EPSILON))).log2()
        };
        let middle = unit.to_geo(
            ((left + right) / 2.0, (top + bottom) / 2.0),
            (0.0, 0.0),
            tile,
        );
        let next = Self {
            center: middle,
            zoom: zoom.max(self.zoom).clamp(least, most),
        };
        let (x, y) = project(middle);
        let side = next.world(tile);
        next.centered((x * side, y * side), size, tile)
    }

    /// The tiles that cover a view, cut at the nearest zoom within `zooms` and scaled to the view's.
    pub(crate) fn tiles(&self, (w, h): (f32, f32), tile: f32, zooms: (u8, u8)) -> Vec<Laid> {
        if w <= 0.0 || h <= 0.0 {
            return Vec::new();
        }
        let z = (self.zoom.round() as u8).clamp(zooms.0, zooms.1);
        let count = 1i64 << z;
        let side = f64::from(tile) * (self.zoom - f64::from(z)).exp2();
        let (cx, cy) = self.middle(tile);
        let (left, top) = (f64::from(w) / 2.0 - cx, f64::from(h) / 2.0 - cy);
        let span =
            |from: f64, to: f64| (from / side).floor() as i64..=(to / side).ceil() as i64 - 1;
        let edge = |start: f64, ix: i64| (start + ix as f64 * side).round() as f32;
        let rows = span(-top, f64::from(h) - top);
        let (first, last) = ((*rows.start()).max(0), (*rows.end()).min(count - 1));
        span(-left, f64::from(w) - left)
            .flat_map(|column| {
                (first..=last).map(move |row| {
                    let (x, y) = (edge(left, column), edge(top, row));
                    Laid {
                        tile: Tile {
                            z,
                            x: column.rem_euclid(count) as u32,
                            y: row as u32,
                        },
                        column,
                        x,
                        y,
                        w: edge(left, column + 1) - x,
                        h: edge(top, row + 1) - y,
                    }
                })
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "geo_tests.rs"]
mod tests;
