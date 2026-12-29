use derive_more::{Add, From, Mul};
use nalgebra::{Point3, Vector2, Vector3};
use std::f64::consts::PI;
use std::fs::File;
use std::io::{BufWriter, Write};

type Point3f = Point3<f64>;
type Vec2f = Vector2<f64>;
type Vec3f = Vector3<f64>;

#[derive(Add, Mul, From)]
struct Color(Vec3f);
impl Color {
    fn new(r: f64, g: f64, b: f64) -> Self {
        Self(Vec3f::new(r, g, b))
    }
    fn to_rgb(&self) -> Rgb {
        let c = |v: f64| (256.0 * v.clamp(0.0, 0.999)) as u8;
        Rgb([c(self.0.x), c(self.0.y), c(self.0.z)])
    }
    fn lerp(&self, other: &Color, t: f64) -> Color {
        Color(self.0.lerp(&other.0, t))
    }
}

#[derive(Clone)]
struct Rgb([u8; 3]);

struct Ray {
    position: Point3f,
    direction: Vec3f,
}
impl Ray {
    fn at(&self, t: f64) -> Point3f {
        self.position + self.direction * t
    }
}

struct Viewport {
    uv_origin: Point3f,
    u: Vec3f,
    v: Vec3f,
}
impl Viewport {
    fn new(center: Point3f, dim: Vec2f) -> Self {
        let u = dim.x * Vec3f::x();
        let v = dim.y * Vec3f::y();
        let uv_origin = center - u / 2.0 - v / 2.0;
        Self { uv_origin, u, v }
    }

    fn point_at(&self, tu: f64, tv: f64) -> Point3f {
        self.uv_origin + tu * self.u + tv * self.v
    }
}

struct Image {
    nx: u32,
    ny: u32,
    buffer: Vec<Rgb>,
}
impl Image {
    fn new(nx: u32, ny: u32) -> Self {
        Self {
            nx,
            ny,
            buffer: vec![Rgb([0; 3]); (nx * ny) as usize],
        }
    }

    fn set(&mut self, x: u32, y: u32, color: Color) {
        let i = (y * self.nx + x) as usize;
        self.buffer[i] = color.to_rgb();
    }

    fn write_to(&self, path: &str) -> std::io::Result<()> {
        let mut file = BufWriter::new(File::create(path)?);
        writeln!(file, "P6\n{} {}\n255", self.nx, self.ny)?;
        for row in self.buffer.chunks(self.nx as usize).rev() {
            for pixel in row {
                file.write_all(&pixel.0)?;
            }
        }
        Ok(())
    }
}

struct Camera {
    position: Point3f,
    viewport: Viewport,
}
impl Camera {
    fn new(position: Point3f, viewport: Viewport) -> Self {
        Self { position, viewport }
    }

    fn render(&self, spheres: &[Sphere], nx: u32, ny: u32) -> Image {
        let mut image = Image::new(nx, ny);
        let du = 1.0 / nx as f64;
        let dv = 1.0 / ny as f64;
        for y in 0..ny {
            for x in 0..nx {
                let tu = (x as f64 + 0.5) * du;
                let tv = (y as f64 + 0.5) * dv;
                let target = self.viewport.point_at(tu, tv);
                let ray = Ray {
                    position: self.position,
                    direction: target - self.position,
                };
                image.set(x, y, world_color(spheres, &ray));
            }
        }
        image
    }
}

struct Sphere {
    position: Point3f,
    radius: f64,
}
impl Sphere {
    fn new(position: Point3f, radius: f64) -> Self {
        Self { position, radius }
    }
}

fn raycast(sphere: &Sphere, ray: &Ray) -> Option<f64> {
    let oc = sphere.position - ray.position;
    let a = ray.direction.norm_squared();
    let h = ray.direction.dot(&oc);
    let c = oc.norm_squared() - sphere.radius * sphere.radius;
    let discriminant = h * h - a * c;
    if discriminant < 0.0 { return None; }
    let t = (h - discriminant.sqrt()) / a;
    (t > 0.0).then_some(t)
}

fn world_color(spheres: &[Sphere], ray: &Ray) -> Color {
    let closest_sphere = spheres
        .iter()
        .filter_map(|sphere| raycast(sphere, ray).map(|t| (sphere, t)))
        .min_by(|a, b| a.1.total_cmp(&b.1));

    if let Some((sphere, t)) = closest_sphere {
        let n_hat = (ray.at(t) - sphere.position).normalize();
        return Color::from(0.5 * n_hat.add_scalar(1.0));
    }

    let tlerp = 0.5 * (ray.direction.normalize().y + 1.0);
    let white = Color::new(1.0, 1.0, 1.0);
    let skyblue = Color::new(0.5, 0.7, 1.0);
    white.lerp(&skyblue, tlerp)
}

fn main() -> std::io::Result<()> {
    let aspect = Vec2f::new(16.0, 9.0);

    let camera = {
        let apex = Point3f::origin();
        let fov = 0.75 * PI;
        let viewport_width = 2.0;
        let viewport_distance = 0.5 * viewport_width * (fov * 0.5).tan().recip();
        let center = apex - viewport_distance * Vec3f::z();
        let dim = Vec2f::new(viewport_width, viewport_width / aspect.x * aspect.y);
        Camera::new(apex, Viewport::new(center, dim))
    };

    let spheres = [
        Sphere::new(Point3f::new(0.0, 0.0, -1.0), 0.5),
        Sphere::new(Point3f::new(0.0, -100.5, -1.0), 100.0),
    ];

    let scale = 120.0;
    let n = (aspect * scale).map(|v| v as u32);
    let image = camera.render(&spheres, n.x, n.y);
    image.write_to("/tmp/output.ppm")?;

    Ok(())
}
