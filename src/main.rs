mod geo;

use anyhow::Result;
use clap::Parser;
use gdal::{Dataset, GeoTransformEx, spatial_ref::SpatialRef};
use geo::{ll2xyz, xyz2bbox};
use image::RgbImage;
use indicatif::ParallelProgressIterator;
use proj::Proj;
use rayon::prelude::*;
use std::{fs, process::Command};

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    /// Path of input geotiff
    input_name: String,

    /// Path of output directory
    output_dir: String,

    /// XYZ zoom level to use
    #[arg(short, long, default_value_t = 19)]
    zoom: u32,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let ds = Dataset::open(&args.input_name)?;

    // Calculate raster bounds in native CRS
    let tx = ds.geo_transform()?;
    let (w, h) = ds.raster_size();
    let (x0, y0) = tx.apply(0.0, 0.0);
    let (x1, y1) = tx.apply(w as f64, h as f64);

    // Calculate raster bounds in lat/lon
    println!("x: {x0}--{x1}, y: {y0}--{y1}");
    let proj = Proj::new_known_crs(&ds.projection(), "EPSG:4326", None)?;
    let (lon0, lat0) = proj.convert((x0, y0))?;
    let (lon1, lat1) = proj.convert((x1, y1))?;

    // Calculate xyz tile bounds
    let (x0, y0) = ll2xyz(lon0, lat0, args.zoom);
    let (x1, y1) = ll2xyz(lon1, lat1, args.zoom);

    // Calculate needed raster bounds
    let ((lon_min, _), (_, lat_min)) = xyz2bbox(x0, y0, args.zoom);
    let ((_, lat_max), (lon_max, _)) = xyz2bbox(x1, y1, args.zoom);
    let proj = Proj::new_known_crs("EPSG:4326", "EPSG:3857", None)?;
    let (x_min, y_min) = proj.convert((lon_min, lat_min))?;
    let (x_max, y_max) = proj.convert((lon_max, lat_max))?;

    println!("Min coords: {x_min},{y_min}");
    println!("Max coords: {x_max},{y_max}");

    let out = Command::new("gdalwarp")
        .arg("-t_srs")
        .arg("EPSG:3857")
        .arg("-te")
        .arg(format!("{x_min}"))
        .arg(format!("{y_max}"))
        .arg(format!("{x_max}"))
        .arg(format!("{y_min}"))
        .arg("-ts")
        .arg(format!("{}", 256 * (x1 - x0 + 1)))
        .arg(format!("{}", 256 * (y1 - y0 + 1)))
        .arg("-r")
        .arg("bilinear")
        .arg("-overwrite")
        .arg("-srcnodata")
        .arg("0")
        .arg(args.input_name)
        .arg("dem_tmp.vrt")
        .output()?;
    print!("{}", String::from_utf8(out.stderr)?);

    let _ = (y0..(y1 + 1))
        .into_par_iter()
        .progress_count((y1 - y0 + 1).into())
        .map(|y| {
            let ds = Dataset::open("dem_tmp.vrt").expect("Couldn't open dataset");
            let band = ds.rasterband(1).expect("Couldn't open raster band");
            let wy = ((y - y0) * 256) as isize;
            for x in x0..(x1 + 1) {
                let wx = ((x - x0) * 256) as isize;
                let buffer = band
                    .read_as::<f32>((wx, wy), (256, 256), (256, 256), None)
                    .expect("Couldn't read raster data");

                let img = RgbImage::from_fn(256, 256, |x, y| {
                    let h = buffer[(y as usize, x as usize)];
                    let val = ((h + 10_000.0) * 10.0).round() as u32;
                    let r = ((val >> 16) & 255) as u8;
                    let g = ((val >> 8) & 255) as u8;
                    let b = (val & 255) as u8;
                    // Debug: grayscale 0-2000
                    // let r = (h * (255.0 / 2000.0)).clamp(0.0, 255.0) as u8;
                    // let g = r;
                    // let b = r;
                    image::Rgb([r, g, b])
                });
                let dir = format!("{}/{}/{x}/", args.output_dir, args.zoom);
                let _ = fs::create_dir_all(&dir);
                let _ = img.save(format!("{dir}/{y}.webp"));
            }
        })
        .collect::<Vec<_>>();
    Ok(())
}
