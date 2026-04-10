use std::f64::consts::PI;

pub fn ll2xyz(lon: f64, lat: f64, zoom: u32) -> (u32, u32) {
    let x = ((lon + 180.0) / 360.0 * (1 << zoom) as f64).floor() as u32;
    let y = ((1.0 - (lat.to_radians().tan() + 1.0 / lat.to_radians().cos()).ln() / PI) / 2.0
        * (1 << zoom) as f64)
        .floor() as u32;
    (x, y)
}

pub fn xyz2bbox(x: u32, y: u32, z: u32) -> ((f64, f64), (f64, f64)) {
    let n = 2.0f64.powi(z as i32);
    let lon_min = x as f64 / n * 360.0 - 180.0;
    let lon_max = (x as f64 + 1.0) / n * 360.0 - 180.0;

    let lat_min_rad = PI * (1.0 - 2.0 * (y as f64 + 1.0) / n);
    let lat_max_rad = PI * (1.0 - 2.0 * y as f64 / n);

    let lat_min = lat_min_rad.sinh().atan().to_degrees();
    let lat_max = lat_max_rad.sinh().atan().to_degrees();

    ((lon_min, lat_min), (lon_max, lat_max))
}
