use crate::geometry::{EPSILON, Hit, Ray, Shape};
use glam::{Vec3, vec3};

#[derive(Clone, Copy)]
pub struct Bounds {
    min: Vec3,
    max: Vec3,
}

impl Bounds {
    fn shape(shape: Shape) -> Option<Self> {
        match shape {
            Shape::Sphere { center, radius } => Some(Self {
                min: center - radius,
                max: center + radius,
            }),
            Shape::Block { min, max } => Some(Self { min, max }),
            Shape::Ring {
                center,
                outer,
                half_depth,
                ..
            } => {
                let extent = vec3(outer, outer, half_depth);
                Some(Self {
                    min: center - extent,
                    max: center + extent,
                })
            }
            Shape::Ground => None,
        }
    }

    fn union(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    fn entry(self, ray: Ray, limit: f32) -> Option<f32> {
        let mut near = EPSILON;
        let mut far = limit;
        for axis in 0..3 {
            let direction = ray.direction[axis];
            if direction.abs() < 1e-12 {
                if ray.origin[axis] < self.min[axis] || ray.origin[axis] > self.max[axis] {
                    return None;
                }
            } else {
                let a = (self.min[axis] - ray.origin[axis]) / direction;
                let b = (self.max[axis] - ray.origin[axis]) / direction;
                near = near.max(a.min(b));
                far = far.min(a.max(b));
                if near > far {
                    return None;
                }
            }
        }
        Some(near)
    }
}

enum Node {
    Leaf {
        bounds: Bounds,
        objects: Vec<usize>,
    },
    Branch {
        bounds: Bounds,
        left: Box<Node>,
        right: Box<Node>,
    },
}

impl Node {
    fn build(mut entries: Vec<(usize, Bounds)>) -> Self {
        let bounds = entries
            .iter()
            .skip(1)
            .fold(entries[0].1, |b, entry| b.union(entry.1));
        if entries.len() <= 4 {
            return Self::Leaf {
                bounds,
                objects: entries.iter().map(|entry| entry.0).collect(),
            };
        }
        let extent = bounds.max - bounds.min;
        let axis = if extent.x >= extent.y && extent.x >= extent.z {
            0
        } else if extent.y >= extent.z {
            1
        } else {
            2
        };
        entries.sort_by(|a, b| {
            (a.1.min[axis] + a.1.max[axis]).total_cmp(&(b.1.min[axis] + b.1.max[axis]))
        });
        let right = entries.split_off(entries.len() / 2);
        Self::Branch {
            bounds,
            left: Box::new(Self::build(entries)),
            right: Box::new(Self::build(right)),
        }
    }

    fn bounds(&self) -> Bounds {
        match self {
            Self::Leaf { bounds, .. } | Self::Branch { bounds, .. } => *bounds,
        }
    }

    fn trace(&self, shapes: &[Shape], ray: Ray, nearest: &mut Nearest, tests: &mut u32) {
        if self.bounds().entry(ray, nearest.limit).is_none() {
            return;
        }
        match self {
            Self::Leaf { objects, .. } => {
                for &id in objects {
                    nearest.test(shapes, id, ray, tests);
                }
            }
            Self::Branch { left, right, .. } => {
                let a = left
                    .bounds()
                    .entry(ray, nearest.limit)
                    .unwrap_or(f32::INFINITY);
                let b = right
                    .bounds()
                    .entry(ray, nearest.limit)
                    .unwrap_or(f32::INFINITY);
                let (first, second) = if a <= b { (left, right) } else { (right, left) };
                first.trace(shapes, ray, nearest, tests);
                second.trace(shapes, ray, nearest, tests);
            }
        }
    }
}

struct Nearest {
    limit: f32,
    result: Option<(usize, Hit)>,
}

impl Nearest {
    fn test(&mut self, shapes: &[Shape], id: usize, ray: Ray, tests: &mut u32) {
        *tests += 1;
        if let Some(hit) = shapes[id].hit(ray, self.limit) {
            self.limit = hit.distance;
            self.result = Some((id, hit));
        }
    }
}

/// The infinite plane is kept outside the hierarchy, whose bounds are finite.
pub struct Bvh {
    root: Option<Node>,
    unbounded: Vec<usize>,
}

impl Bvh {
    pub fn new(shapes: &[Shape]) -> Self {
        let entries: Vec<_> = shapes
            .iter()
            .enumerate()
            .filter_map(|(id, shape)| Bounds::shape(*shape).map(|bounds| (id, bounds)))
            .collect();
        let unbounded = shapes
            .iter()
            .enumerate()
            .filter_map(|(id, shape)| matches!(shape, Shape::Ground).then_some(id))
            .collect();
        Self {
            root: (!entries.is_empty()).then(|| Node::build(entries)),
            unbounded,
        }
    }

    pub fn hit(
        &self,
        shapes: &[Shape],
        ray: Ray,
        limit: f32,
        accelerated: bool,
        tests: &mut u32,
    ) -> Option<(usize, Hit)> {
        let mut nearest = Nearest {
            limit,
            result: None,
        };
        if accelerated {
            for &id in &self.unbounded {
                nearest.test(shapes, id, ray, tests);
            }
            if let Some(root) = &self.root {
                root.trace(shapes, ray, &mut nearest, tests);
            }
        } else {
            for id in 0..shapes.len() {
                nearest.test(shapes, id, ray, tests);
            }
        }
        nearest.result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sampling::Sampler;
    #[test]
    fn hierarchy_matches_brute_force_and_reduces_tests() {
        let mut shapes = Vec::new();
        for z in -5..=5 {
            for x in -5..=5 {
                shapes.push(Shape::Sphere {
                    center: vec3(x as f32, 0.5, z as f32),
                    radius: 0.3,
                });
            }
        }
        shapes.push(Shape::Ground);
        shapes.push(Shape::Block {
            min: vec3(-1.0, 2.0, -1.0),
            max: vec3(1.0, 3.0, 1.0),
        });
        shapes.push(Shape::Ring {
            center: vec3(0.0, 5.0, 0.0),
            inner: 0.5,
            outer: 1.0,
            half_depth: 0.2,
        });
        let bvh = Bvh::new(&shapes);
        let mut rng = Sampler::new(0, 0, 13);
        let (mut fast_tests, mut slow_tests) = (0, 0);
        for _ in 0..2000 {
            let ray = Ray {
                origin: vec3(
                    16.0 * rng.next() - 8.0,
                    8.0 * rng.next(),
                    16.0 * rng.next() - 8.0,
                ),
                direction: vec3(rng.next() - 0.5, rng.next() - 0.5, rng.next() - 0.5).normalize(),
            };
            let limit = 30.0 * rng.next();
            let fast = bvh.hit(&shapes, ray, limit, true, &mut fast_tests);
            let slow = bvh.hit(&shapes, ray, limit, false, &mut slow_tests);
            assert_eq!(fast.map(|v| v.0), slow.map(|v| v.0));
            if let (Some((_, a)), Some((_, b))) = (fast, slow) {
                assert!((a.distance - b.distance).abs() < 1e-5);
            }
        }
        assert!(fast_tests * 4 < slow_tests);
    }
    #[test]
    fn slab_parallel_boundary_and_inside_rays_are_valid() {
        let bounds = Bounds {
            min: -Vec3::ONE,
            max: Vec3::ONE,
        };
        assert!(
            bounds
                .entry(
                    Ray {
                        origin: Vec3::X,
                        direction: Vec3::Y
                    },
                    10.0
                )
                .is_some()
        );
        assert!(
            bounds
                .entry(
                    Ray {
                        origin: Vec3::X * 2.0,
                        direction: Vec3::Y
                    },
                    10.0
                )
                .is_none()
        );
        assert!(
            bounds
                .entry(
                    Ray {
                        origin: Vec3::ZERO,
                        direction: Vec3::Z
                    },
                    10.0
                )
                .is_some()
        );
    }
}
