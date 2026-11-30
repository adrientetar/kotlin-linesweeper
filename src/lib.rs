use kurbo::{BezPath, PathEl, Point, Shape};
use linesweeper::topology::{BinaryWindingNumber, OneOfTwo, Topology, WindingNumber};
use linesweeper::{binary_op_with_eps, BinaryOp, Error as LsError, FillRule as LsFillRule};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

#[derive(uniffi::Object)]
pub struct BezierPath {
    path: Mutex<BezPath>,
}

#[derive(uniffi::Enum)]
pub enum BooleanOperation {
    Union,
    Intersection,
    Difference,
    Xor,
}

#[derive(uniffi::Enum)]
pub enum FillRule {
    EvenOdd,
    NonZero,
}

#[derive(uniffi::Enum)]
pub enum PathSegment {
    MoveTo { x: f64, y: f64 },
    LineTo { x: f64, y: f64 },
    QuadTo { cp_x: f64, cp_y: f64, x: f64, y: f64 },
    CurveTo { cp1_x: f64, cp1_y: f64, cp2_x: f64, cp2_y: f64, x: f64, y: f64 },
    ClosePath,
}

#[derive(uniffi::Error, thiserror::Error, Debug)]
pub enum LineSweeperError {
    #[error("Input contained infinite values")]
    InfiniteInput,
    #[error("Input contained NaN values")]
    NaNInput,
    #[error("Linesweeper internal error: {0}")]
    InternalError(String),
}

impl From<LsError> for LineSweeperError {
    fn from(err: LsError) -> Self {
        match err {
            LsError::Infinity => LineSweeperError::InfiniteInput,
            LsError::NaN => LineSweeperError::NaNInput,
            _ => LineSweeperError::InternalError(format!("{:?}", err)),
        }
    }
}

impl From<BooleanOperation> for BinaryOp {
    fn from(op: BooleanOperation) -> Self {
        match op {
            BooleanOperation::Union => BinaryOp::Union,
            BooleanOperation::Intersection => BinaryOp::Intersection,
            BooleanOperation::Difference => BinaryOp::Difference,
            BooleanOperation::Xor => BinaryOp::Xor,
        }
    }
}

impl From<FillRule> for LsFillRule {
    fn from(rule: FillRule) -> Self {
        match rule {
            FillRule::EvenOdd => LsFillRule::EvenOdd,
            FillRule::NonZero => LsFillRule::NonZero,
        }
    }
}

#[uniffi::export]
impl BezierPath {
    /// Create a new empty BezierPath
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self {
            path: Mutex::new(BezPath::new()),
        }
    }
}

impl BezierPath {
    /// Create a BezierPath from an existing kurbo BezPath
    fn from_kurbo_path(kurbo_path: BezPath) -> Self {
        Self {
            path: Mutex::new(kurbo_path),
        }
    }
}

#[uniffi::export]
impl BezierPath {

    /// Move to a point without drawing
    pub fn move_to(&self, x: f64, y: f64) {
        self.path.lock().unwrap().move_to(Point::new(x, y));
    }

    /// Draw a line to a point
    pub fn line_to(&self, x: f64, y: f64) {
        self.path.lock().unwrap().line_to(Point::new(x, y));
    }

    /// Draw a cubic Bezier curve
    pub fn curve_to(&self, cp1_x: f64, cp1_y: f64, cp2_x: f64, cp2_y: f64, x: f64, y: f64) {
        self.path.lock().unwrap().curve_to(
            Point::new(cp1_x, cp1_y),
            Point::new(cp2_x, cp2_y),
            Point::new(x, y),
        );
    }

    /// Draw a quadratic Bezier curve
    pub fn quad_to(&self, cp_x: f64, cp_y: f64, x: f64, y: f64) {
        self.path.lock().unwrap().quad_to(
            Point::new(cp_x, cp_y),
            Point::new(x, y),
        );
    }

    /// Close the current path
    pub fn close_path(&self) {
        self.path.lock().unwrap().close_path();
    }

    /// Get all segments in the path
    pub fn get_segments(&self) -> Vec<PathSegment> {
        let path = self.path.lock().unwrap();
        let mut segments = Vec::new();

        for el in path.elements() {
            match el {
                PathEl::MoveTo(p) => {
                    segments.push(PathSegment::MoveTo { x: p.x, y: p.y });
                }
                PathEl::LineTo(p) => {
                    segments.push(PathSegment::LineTo { x: p.x, y: p.y });
                }
                PathEl::QuadTo(p1, p2) => {
                    segments.push(PathSegment::QuadTo {
                        cp_x: p1.x,
                        cp_y: p1.y,
                        x: p2.x,
                        y: p2.y,
                    });
                }
                PathEl::CurveTo(p1, p2, p3) => {
                    segments.push(PathSegment::CurveTo {
                        cp1_x: p1.x,
                        cp1_y: p1.y,
                        cp2_x: p2.x,
                        cp2_y: p2.y,
                        x: p3.x,
                        y: p3.y,
                    });
                }
                PathEl::ClosePath => {
                    segments.push(PathSegment::ClosePath);
                }
            }
        }

        segments
    }

    /// Returns true if the regions filled by this path and `other` don't overlap.
    ///
    /// Touching at a single point still counts as disjoint; sharing an edge does not.
    pub fn is_disjoint_from(
        &self,
        other: &BezierPath,
        fill_rule: FillRule,
    ) -> Result<bool, LineSweeperError> {
        let a = self.to_kurbo_path();
        let b = other.to_kurbo_path();
        let eps = default_eps(&[&a, &b])?;
        let top = Topology::<BinaryWindingNumber>::from_paths([(&a, OneOfTwo::A), (&b, OneOfTwo::B)], eps)
            .map_err(LsError::from)?;
        let rule = LsFillRule::from(fill_rule);
        // Same check as upstream `Topology::is_disjoint`, which also prints `dbg!` output.
        // Like upstream, this includes segments deleted when coincident edges were merged.
        let disjoint = top.orig_seg.indices().all(|idx| {
            let cw = top.winding_clockwise(idx.first_half());
            let ccw = top.winding_counter_clockwise(idx.first_half());
            let touches_a = rule.is_inside(cw.shape_a) || rule.is_inside(ccw.shape_a);
            let touches_b = rule.is_inside(cw.shape_b) || rule.is_inside(ccw.shape_b);
            !(touches_a && touches_b)
        });
        Ok(disjoint)
    }

    /// Partitions this path's contours into groups of contours that interact.
    ///
    /// Contour `i` is the one started by the `i`-th `moveTo` call (`closePath` doesn't
    /// start a contour). Two contours are in the same group when the regions they
    /// enclose (each under `fill_rule` on its own) overlap or share an edge,
    /// transitively. Touching at a single point doesn't count, and a contour nested
    /// inside another one (such as a counter) is grouped with it. Every contour is in
    /// exactly one group; groups are sorted and ordered by their first index.
    ///
    /// See [`ContourGroup::is_simple`] for which groups a union would change.
    pub fn contour_groups(&self, fill_rule: FillRule) -> Result<Vec<ContourGroup>, LineSweeperError> {
        let path = self.to_kurbo_path();
        let eps = default_eps(&[&path])?;
        let contours = split_contours(&path);
        let top = Topology::<ContourWinding>::from_paths(
            contours.iter().enumerate().map(|(i, c)| (c, i as u32)),
            eps,
        )
        .map_err(LsError::from)?;

        let rule = LsFillRule::from(fill_rule);
        let mut groups = UnionFind::new(contours.len());
        // Include segments deleted when coincident edges were merged, as upstream's
        // `is_disjoint` does, so zero-width overlaps (spikes, shared edges) still connect.
        for idx in top.orig_seg.indices() {
            let half = idx.first_half();
            let mut inside = [top.winding_clockwise(half), top.winding_counter_clockwise(half)]
                .into_iter()
                .flat_map(|w| w.0.iter())
                .filter(|(_, winding)| rule.is_inside(*winding))
                .map(|(contour, _)| *contour as usize);
            if let Some(first) = inside.next() {
                for contour in inside {
                    groups.union(first, contour);
                }
            }
        }

        // A group is simple when its boundary is made of non-overlapping single edges
        // meeting two at a time, and its total winding stays within -1..=1.
        let mut simple = vec![true; contours.len()];
        // A deleted segment was coincident with another edge (a shared edge, or a contour
        // doubling back on itself), which a union would change.
        let live: HashSet<_> = top.segment_indices().collect();
        for idx in top.orig_seg.indices().filter(|idx| !live.contains(idx)) {
            let half = idx.first_half();
            let cw = top.winding_clockwise(half);
            let ccw = top.winding_counter_clockwise(half);
            for (contour, _) in cw.0.iter().chain(&ccw.0) {
                let root = groups.find(*contour as usize);
                simple[root] = false;
            }
        }
        let mut point_degree: HashMap<(usize, u64, u64), u32> = HashMap::new();
        for idx in live.iter().copied() {
            let half = idx.first_half();
            let cw = top.winding_clockwise(half);
            let ccw = top.winding_counter_clockwise(half);
            let changed: Vec<usize> = (ccw.clone() + cw.negated())
                .0
                .into_iter()
                .map(|(contour, delta)| {
                    if delta.abs() != 1 {
                        let root = groups.find(contour as usize);
                        simple[root] = false;
                    }
                    contour as usize
                })
                .collect();
            let Some(&owner) = changed.first() else {
                // Edges that cancel out (e.g. a contour doubling back on itself).
                for (contour, _) in cw.0.iter().chain(&ccw.0) {
                    let root = groups.find(*contour as usize);
                    simple[root] = false;
                }
                continue;
            };
            let root = groups.find(owner);
            if changed.len() > 1 {
                simple[root] = false;
            }
            let group_winding = |w: &ContourWinding| -> i32 {
                w.0.iter()
                    .filter(|(c, _)| groups.find(*c as usize) == root)
                    .map(|(_, winding)| winding)
                    .sum()
            };
            if group_winding(cw).abs() > 1 || group_winding(ccw).abs() > 1 {
                simple[root] = false;
            }
            for end in [half, idx.second_half()] {
                let p = top.point(end);
                *point_degree
                    .entry((root, (p.x + 0.0).to_bits(), (p.y + 0.0).to_bits()))
                    .or_default() += 1;
            }
        }
        for ((root, _, _), degree) in point_degree {
            if degree != 2 {
                simple[root] = false;
            }
        }

        Ok(groups
            .into_groups()
            .into_iter()
            .map(|contours| {
                let is_simple = simple[contours[0] as usize];
                ContourGroup { contours, is_simple }
            })
            .collect())
    }
}

impl BezierPath {
    /// Get a clone of the internal kurbo path
    fn to_kurbo_path(&self) -> BezPath {
        self.path.lock().unwrap().clone()
    }
}

/// Validates the input and returns the accuracy `linesweeper::binary_op` would use for it.
fn default_eps(paths: &[&BezPath]) -> Result<f64, LineSweeperError> {
    // Check every coordinate: the bounding box ignores NaN, and linesweeper panics on it.
    let coords = || {
        paths
            .iter()
            .flat_map(|p| p.elements())
            .flat_map(|el| match *el {
                PathEl::MoveTo(p) | PathEl::LineTo(p) => vec![p],
                PathEl::QuadTo(p1, p2) => vec![p1, p2],
                PathEl::CurveTo(p1, p2, p3) => vec![p1, p2, p3],
                PathEl::ClosePath => vec![],
            })
            .flat_map(|p| [p.x, p.y])
    };
    if coords().any(f64::is_nan) {
        return Err(LineSweeperError::NaNInput);
    }
    if coords().any(f64::is_infinite) {
        return Err(LineSweeperError::InfiniteInput);
    }
    let bbox = paths
        .iter()
        .map(|p| p.bounding_box())
        .reduce(|a, b| a.union(b))
        .unwrap_or_default();
    let min = bbox.min_x().min(bbox.min_y());
    let max = bbox.max_x().max(bbox.max_y());
    Ok((min.abs().max(max.abs()) * (f64::EPSILON * 64.0)).max(1e-6))
}

/// Splits a path into one path per `moveTo`, keeping empty contours so indices match.
fn split_contours(path: &BezPath) -> Vec<BezPath> {
    let mut contours: Vec<BezPath> = Vec::new();
    for el in path.elements() {
        if matches!(el, PathEl::MoveTo(_)) || contours.is_empty() {
            contours.push(BezPath::new());
        }
        contours.last_mut().unwrap().push(*el);
    }
    contours
}

/// Winding numbers tracked separately per contour, as sorted `(contour, winding)` pairs
/// with no zero entries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct ContourWinding(Vec<(u32, i32)>);

impl std::ops::Add for ContourWinding {
    type Output = Self;

    fn add(mut self, rhs: Self) -> Self {
        self += rhs;
        self
    }
}

impl std::ops::AddAssign for ContourWinding {
    fn add_assign(&mut self, rhs: Self) {
        for (contour, winding) in rhs.0 {
            match self.0.binary_search_by_key(&contour, |(c, _)| *c) {
                Ok(i) => {
                    self.0[i].1 += winding;
                    if self.0[i].1 == 0 {
                        self.0.remove(i);
                    }
                }
                Err(i) => self.0.insert(i, (contour, winding)),
            }
        }
    }
}

impl ContourWinding {
    fn negated(&self) -> Self {
        Self(self.0.iter().map(|(c, w)| (*c, -w)).collect())
    }
}

impl WindingNumber for ContourWinding {
    type Tag = u32;

    fn single(tag: u32, positive: bool) -> Self {
        Self(vec![(tag, if positive { 1 } else { -1 })])
    }

    fn of_tag(&self, tag: u32) -> Self {
        Self(self.0.iter().copied().filter(|(c, _)| *c == tag).collect())
    }
}

struct UnionFind(Vec<usize>);

impl UnionFind {
    fn new(n: usize) -> Self {
        Self((0..n).collect())
    }

    fn find(&self, mut i: usize) -> usize {
        while self.0[i] != i {
            i = self.0[i];
        }
        i
    }

    fn union(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        // Keep the smallest index as the root so groups come out in a stable order.
        let (root, child) = if a < b { (a, b) } else { (b, a) };
        self.0[child] = root;
    }

    fn into_groups(self) -> Vec<Vec<i32>> {
        let mut groups: Vec<Vec<i32>> = vec![Vec::new(); self.0.len()];
        for i in 0..self.0.len() {
            let root = self.find(i);
            groups[root].push(i as i32);
        }
        groups.retain(|g| !g.is_empty());
        groups
    }
}

fn convert_contours_to_paths(contours: linesweeper::topology::Contours) -> Vec<BezierPath> {
    contours
        .contours()
        .map(|contour| {
            BezierPath::from_kurbo_path(contour.path.clone())
        })
        .collect()
}


/// A set of contours that interact with each other, from [`BezierPath::contour_groups`].
#[derive(uniffi::Record, Debug, Clone, PartialEq)]
pub struct ContourGroup {
    /// Contour indices, in increasing order.
    pub contours: Vec<i32>,
    /// True when the contours don't cross, touch or overlap each other or themselves,
    /// share no edges, and the winding number of the group stays within -1..=1
    /// (so holes are drawn in the opposite direction from their outer contour).
    ///
    /// With the non-zero fill rule, a union of a simple group returns the same
    /// contours, except that directions may be reversed and start points moved.
    /// This doesn't depend on contour direction, and doesn't depend on the fill rule
    /// passed to `contour_groups`, so it's conservative for even-odd fills.
    pub is_simple: bool,
}

// Create a wrapper for the result since UniFFI doesn't support Vec<Object>
#[derive(uniffi::Record)]
pub struct BooleanOperationResult {
    pub paths: Vec<std::sync::Arc<BezierPath>>,
}

#[uniffi::export]
pub fn boolean_operation(
    path_a: &BezierPath,
    path_b: &BezierPath,
    operation: BooleanOperation,
    fill_rule: FillRule,
) -> Result<BooleanOperationResult, LineSweeperError> {
    // Convert our paths to kurbo paths
    let kurbo_a = path_a.to_kurbo_path();
    let kurbo_b = path_b.to_kurbo_path();

    let eps = default_eps(&[&kurbo_a, &kurbo_b])?;
    let result = binary_op_with_eps(
        &kurbo_a,
        &kurbo_b,
        LsFillRule::from(fill_rule),
        BinaryOp::from(operation),
        eps,
    )?;

    // Convert results back to our BezierPath type
    let paths = convert_contours_to_paths(result)
        .into_iter()
        .map(std::sync::Arc::new)
        .collect();

    Ok(BooleanOperationResult { paths })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add_rect(path: &BezierPath, x0: f64, y0: f64, x1: f64, y1: f64, ccw: bool) {
        path.move_to(x0, y0);
        if ccw {
            path.line_to(x1, y0);
            path.line_to(x1, y1);
            path.line_to(x0, y1);
        } else {
            path.line_to(x0, y1);
            path.line_to(x1, y1);
            path.line_to(x1, y0);
        }
        path.close_path();
    }

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> BezierPath {
        let path = BezierPath::new();
        add_rect(&path, x0, y0, x1, y1, true);
        path
    }

    fn groups(path: &BezierPath) -> Vec<(Vec<i32>, bool)> {
        path.contour_groups(FillRule::NonZero)
            .unwrap()
            .into_iter()
            .map(|g| (g.contours, g.is_simple))
            .collect()
    }

    #[test]
    fn test_is_disjoint_from() {
        let a = rect(0.0, 0.0, 10.0, 10.0);
        assert!(a.is_disjoint_from(&rect(20.0, 0.0, 30.0, 10.0), FillRule::NonZero).unwrap());
        assert!(a.is_disjoint_from(&rect(10.0, 10.0, 20.0, 20.0), FillRule::NonZero).unwrap());
        assert!(!a.is_disjoint_from(&rect(5.0, 5.0, 15.0, 15.0), FillRule::NonZero).unwrap());
        assert!(!a.is_disjoint_from(&rect(10.0, 0.0, 20.0, 10.0), FillRule::NonZero).unwrap());
        assert!(!a.is_disjoint_from(&rect(2.0, 2.0, 8.0, 8.0), FillRule::NonZero).unwrap());
        assert!(a.is_disjoint_from(&BezierPath::new(), FillRule::NonZero).unwrap());
    }

    #[test]
    fn test_contour_groups_disjoint_or_corner_touching_squares_are_simple_in_either_direction() {
        let path = BezierPath::new();
        add_rect(&path, 0.0, 0.0, 10.0, 10.0, true);
        add_rect(&path, 20.0, 0.0, 30.0, 10.0, false);
        add_rect(&path, 10.0, 10.0, 20.0, 20.0, true);
        assert_eq!(
            groups(&path),
            vec![(vec![0], true), (vec![1], true), (vec![2], true)]
        );
    }

    #[test]
    fn test_contour_groups_counters() {
        let opposite = BezierPath::new();
        add_rect(&opposite, 0.0, 0.0, 10.0, 10.0, false);
        add_rect(&opposite, 2.0, 2.0, 8.0, 8.0, true);
        assert_eq!(groups(&opposite), vec![(vec![0, 1], true)]);

        let same = BezierPath::new();
        add_rect(&same, 0.0, 0.0, 10.0, 10.0, true);
        add_rect(&same, 2.0, 2.0, 8.0, 8.0, true);
        assert_eq!(groups(&same), vec![(vec![0, 1], false)]);
    }

    #[test]
    fn test_contour_groups_overlapping_and_shared_edges() {
        let overlapping = BezierPath::new();
        add_rect(&overlapping, 0.0, 0.0, 10.0, 10.0, true);
        add_rect(&overlapping, 50.0, 0.0, 60.0, 10.0, true);
        add_rect(&overlapping, 5.0, 5.0, 15.0, 15.0, true);
        assert_eq!(
            groups(&overlapping),
            vec![(vec![0, 2], false), (vec![1], true)]
        );

        for ccw in [true, false] {
            let shared = BezierPath::new();
            add_rect(&shared, 0.0, 0.0, 10.0, 10.0, true);
            add_rect(&shared, 10.0, 0.0, 20.0, 10.0, ccw);
            assert_eq!(groups(&shared), vec![(vec![0, 1], false)]);
        }
    }

    #[test]
    fn test_contour_groups_self_intersecting_contours() {
        let figure_eight = BezierPath::new();
        figure_eight.move_to(0.0, 0.0);
        figure_eight.line_to(10.0, 10.0);
        figure_eight.line_to(10.0, 0.0);
        figure_eight.line_to(0.0, 10.0);
        figure_eight.close_path();
        assert_eq!(groups(&figure_eight), vec![(vec![0], false)]);

        // A contour that loops around twice over part of its area.
        let looped = BezierPath::new();
        looped.move_to(0.0, 0.0);
        looped.line_to(10.0, 0.0);
        looped.line_to(10.0, 10.0);
        looped.line_to(5.0, 10.0);
        looped.line_to(5.0, 5.0);
        looped.line_to(15.0, 5.0);
        looped.line_to(15.0, 15.0);
        looped.line_to(0.0, 15.0);
        looped.close_path();
        assert_eq!(groups(&looped), vec![(vec![0], false)]);
    }

    #[test]
    fn test_contour_groups_indices_follow_move_to_order() {
        let path = BezierPath::new();
        path.move_to(100.0, 100.0); // empty contour
        add_rect(&path, 0.0, 0.0, 10.0, 10.0, true);
        add_rect(&path, 5.0, 5.0, 15.0, 15.0, true);
        assert_eq!(groups(&path), vec![(vec![0], true), (vec![1, 2], false)]);
        assert!(BezierPath::new().contour_groups(FillRule::NonZero).unwrap().is_empty());
    }

    #[test]
    fn test_contour_groups_curves() {
        let path = BezierPath::new();
        path.move_to(0.0, 0.0);
        path.curve_to(0.0, 10.0, 10.0, 10.0, 10.0, 0.0);
        path.close_path();
        assert_eq!(groups(&path), vec![(vec![0], true)]);
    }

    fn spike() -> BezierPath {
        // A triangle with a zero-width spike from (20, 30) out to (50, 30) and back.
        let path = BezierPath::new();
        path.move_to(0.0, 30.0);
        path.line_to(50.0, 30.0);
        path.line_to(20.0, 30.0);
        path.line_to(10.0, 20.0);
        path.close_path();
        path
    }

    #[test]
    fn test_zero_width_spike() {
        // A union removes the spike, so the contour is not simple.
        assert_eq!(groups(&spike()), vec![(vec![0], false)]);
        // Like upstream, an overlap along the spike counts as an overlap.
        let square = rect(40.0, 30.0, 60.0, 40.0);
        assert!(!spike().is_disjoint_from(&square, FillRule::NonZero).unwrap());
        let path = spike();
        add_rect(&path, 40.0, 30.0, 60.0, 40.0, true);
        assert_eq!(groups(&path), vec![(vec![0, 1], false)]);
    }
}

// Generate the UniFFI scaffolding
uniffi::setup_scaffolding!();
