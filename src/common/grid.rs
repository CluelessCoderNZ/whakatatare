use std::any::type_name;
use std::collections::{HashMap, HashSet};
use std::marker::PhantomData;
use std::fmt::{Debug, Display};
use std::hash::Hash;
use std::ops::Add;
use std::str::FromStr;
use anyhow::Context;
use petgraph::prelude::EdgeRef;
use petgraph::visit::{Data, GraphBase, GraphRef, IntoEdgeReferences, IntoEdges, IntoNeighbors, Visitable};
use strum::IntoEnumIterator;
use strum_macros::EnumIter;
use crate::parser::InputParser;


pub struct GridUnit;
pub type Point2D = euclid::Point2D<isize, GridUnit>;
pub type Vector2D = euclid::Vector2D<isize, GridUnit>;
pub type Size2D = euclid::Size2D<isize, GridUnit>;
pub type Box2D = euclid::Box2D<isize, GridUnit>;
pub type Rect = euclid::Rect<isize, GridUnit>;
pub type SideOffsets = euclid::SideOffsets2D<isize, GridUnit>;


pub trait Direction: IntoEnumIterator + Debug + Copy {
    fn delta(&self) -> Vector2D;

    fn rotate(&self) -> Self;
    fn rotate_ccw(&self) -> Self;
    fn reverse(&self) -> Self;
}

#[derive(Debug, EnumIter, PartialEq, Eq, Hash, Clone, Copy)]
pub enum CardinalDirection {
    N,
    E,
    S,
    W,
}

impl CardinalDirection {
    fn side_offset(&self, length: isize) -> SideOffsets {
        match self {
            Self::N => SideOffsets::new(length,0,0,0),
            Self::E => SideOffsets::new(0,length,0,0),
            Self::S => SideOffsets::new(0 ,0, length, 0),
            Self::W => SideOffsets::new(0,0,0,length),
        }
    }
}

impl Direction for CardinalDirection {
    fn delta(&self) -> Vector2D {
        match self {
            Self::N    => Vector2D::new(0, -1),
            Self::E    => Vector2D::new(1 ,0),
            Self::S    => Vector2D::new(0 ,1),
            Self::W    => Vector2D::new(-1,0),
        }
    }

    fn rotate(&self) -> Self {
        match self {
            Self::N    => Self::E,
            Self::E    => Self::S,
            Self::S    => Self::W,
            Self::W    => Self::N,
        }
    }

    fn rotate_ccw(&self) -> Self {
        match self {
            Self::N    => Self::W,
            Self::E    => Self::N,
            Self::S    => Self::E,
            Self::W    => Self::S,
        }
    }

    fn reverse(&self) -> Self {
        match self {
            Self::N    => Self::S,
            Self::E    => Self::W,
            Self::S    => Self::N,
            Self::W    => Self::E,
        }
    }
}

#[derive(Debug, EnumIter, PartialEq, Eq, Hash, Clone, Copy)]
pub enum OrdinalDirection {
    N,
    NE,
    E,
    SE,
    S,
    SW,
    W,
    NW
}

impl Direction for OrdinalDirection {
    fn delta(&self) -> Vector2D {
        match self {
            Self::N    => Vector2D::new(0, -1),
            Self::NE   => Vector2D::new(1 ,-1),
            Self::E    => Vector2D::new(1 ,0),
            Self::SE   => Vector2D::new(1 ,1),
            Self::S    => Vector2D::new(0 ,1),
            Self::SW   => Vector2D::new(-1,1),
            Self::W    => Vector2D::new(-1,0),
            Self::NW   => Vector2D::new(-1,-1),
        }
    }

    fn rotate(&self) -> Self {
        match self {
            Self::N    => Self::NE,
            Self::NE   => Self::E,
            Self::E    => Self::SE,
            Self::SE   => Self::S,
            Self::S    => Self::SW,
            Self::SW   => Self::W,
            Self::W    => Self::NW,
            Self::NW   => Self::N,
        }
    }

    fn rotate_ccw(&self) -> Self {
        match self {
            Self::N    => Self::NW,
            Self::NE   => Self::N,
            Self::E    => Self::NE,
            Self::SE   => Self::E,
            Self::S    => Self::SE,
            Self::SW   => Self::S,
            Self::W    => Self::SW,
            Self::NW   => Self::W,
        }
    }

    fn reverse(&self) -> Self {
        match self {
            Self::N    => Self::S,
            Self::NE   => Self::SW,
            Self::E    => Self::W,
            Self::SE   => Self::NW,
            Self::S    => Self::N,
            Self::SW   => Self::NE,
            Self::W    => Self::E,
            Self::NW   => Self::SE,
        }
    }
}


#[derive(Clone)]
pub struct Grid2D<T> {
    // Invariant: elements.len() == width*height
    pub elements: Vec<T>,
    pub width: isize,
    pub height: isize
}

impl<T> Grid2D<T> {
    pub fn rect(&self) -> Rect {
        Rect::new(Point2D::zero(), self.size())
    }

    pub fn size(&self) -> Size2D {
        Size2D::new(self.width, self.height)
    }

    fn index(&self, point: Point2D) -> Option<isize> {
        if self.rect().contains(point) {
            Some(point.x + self.width * point.y)
        } else {
            None
        }
    }

    pub fn get(&self, point: Point2D) -> Option<&T> {
        self.index(point)
            .and_then(|index| self.elements.get(index as usize))
    }

    pub fn get_mut(&mut self, point: Point2D) -> Option<&mut T> {
        self.index(point)
            .and_then(|index| self.elements.get_mut(index as usize))
    }

    pub fn point_iter(&self) -> impl Iterator<Item = Point2D> + 'static {
        let height = self.height;
        let width = self.width;

        (0..height)
            .flat_map(move |y| (0..width).map(move |x| Point2D::new(x, y)))
    }

    pub fn point_spiral_iter(&self) -> impl Iterator<Item = Point2D> + 'static {
        let mut area = Box2D::from_size(Size2D::new(self.width, self.height));
        let mut current = Point2D::zero();
        let mut dir = CardinalDirection::E;
        let mut limit_reached = area.area() == 0;

        std::iter::from_fn(move || {
            if limit_reached {
                return None;
            }

            if !area.contains(current.add(dir.delta())) {
                dir = dir.rotate();

                // Shrink area until can't and then exit
                let offset = dir.reverse().side_offset(1);
                if area.height() - offset.vertical() <= 0 || area.width() - offset.horizontal() <= 0 {
                    limit_reached = true
                } else {
                    area = area.inner_box(offset)
                }
            };

            let output = current.clone();
            current = current.add(dir.delta());

            Some(output)
        })
    }

    pub fn columns_iter(&self) -> impl Iterator<Item = impl Iterator<Item = Point2D>> + 'static {
        let height = self.height;
        let width = self.width;

        (0..width).map(move |x| {
            (0..height)
                .map(move |y| Point2D::new(x, y))
        })
    }

    pub fn element_iter(&self) -> impl Iterator<Item = (&T, Point2D)> {
        self.point_iter()
            .map(|point| (self.get(point).unwrap(), point))
    }

    pub fn point_neighbours<D: Direction>(
        &self,
        point: Point2D,
    ) -> impl Iterator<Item = Point2D> {
        D::iter()
            .map(move |dir| point + dir.delta())
            .filter(|neighbour| self.rect().contains(*neighbour))
    }

    pub fn element_neighbours<D: Direction>(
        &self,
        point: Point2D,
    ) -> impl Iterator<Item = (&T, Point2D)> {
        self.point_neighbours::<D>(point)
            .map(|neighbour| (self.get(neighbour).unwrap(), neighbour))
    }

}

impl<T> Debug for Grid2D<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct(format!("Grid2D<{}>", type_name::<T>()).as_str())
            .field("width", &self.width)
            .field("height", &self.height)
            .finish()
    }
}

impl<T: Display> Display for Grid2D<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for y in 0..self.height {
            for x in 0..self.width {
                let element = self.get(Point2D::new(x, y)).unwrap();
                write!(f, "{element}")?;
            }

            writeln!(f)?;
        }

        Ok(())
    }
}

pub struct Grid2DHighlight<'a, T> {
    grid: &'a Grid2D<T>,
    pub highlights: HashMap<Point2D, String>,
}

impl<'a, T> Grid2DHighlight<'a, T> {
    pub fn new(grid: &'a Grid2D<T>) -> Self {
        Self {
            grid,
            highlights: HashMap::new(),
        }
    }
}

impl<'a, T: Display> Display for Grid2DHighlight<'a, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for y in 0..self.grid.height {
            for x in 0..self.grid.width {
                let point = Point2D::new(x, y);
                let element = self.grid.get(point).unwrap();

                if let Some(display) = self.highlights.get(&point) {
                    write!(f, "{display}")?;
                } else {
                    write!(f, "{element}")?;
                }
            }

            writeln!(f)?;
        }

        Ok(())
    }
}

impl<T: PartialEq> Grid2D<T> {
    pub fn element_iter_filtered(
        &self,
        search_type: &T
    ) -> impl Iterator<Item = (&T, Point2D)> {
        self.element_iter()
            .filter(|(element, _)| **element == *search_type)
    }

    pub fn element_neighbours_filtered<D: Direction>(
        &self,
        point: Point2D,
        search_type: &T
    ) -> impl Iterator<Item = (&T, Point2D)> {
        self.element_neighbours::<D>(point)
            .filter(|(neighbour, _)| **neighbour == *search_type)
    }
}

impl<T: Clone> Grid2D<T> {
    pub fn new(width: isize, height: isize, fill: T) -> Self {
        Self {
            width,
            height,
            elements: vec![fill; (width * height) as usize]
        }
    }
}

pub struct Grid2DGraph<'a, T, D: Direction> {
    grid: &'a Grid2D<T>,
    pub _direction: PhantomData<D>
}

impl<'a, T, D: Direction> Copy for Grid2DGraph<'a, T, D> {}

impl<'a, T, D: Direction> Clone for Grid2DGraph<'a, T, D> {
    fn clone(&self) -> Self {
        Self {
            grid: self.grid,
            _direction: PhantomData
        }
    }
}

impl<'a, T, D: Direction> Grid2DGraph<'a, T, D> {
    pub fn new(grid: &'a Grid2D<T>) -> Self {
        Self {
            grid,
            _direction: PhantomData
        }
    }
}

impl<'a, T, D: Direction>  GraphBase for Grid2DGraph<'a, T, D> {
    type EdgeId = (Point2D, Point2D);
    type NodeId = Point2D;
}

impl<'a, T, D: Direction> Data for Grid2DGraph<'a, T, D> {
    type NodeWeight = ();
    type EdgeWeight = usize;
}

impl<'a, T, D: Direction>  GraphRef for Grid2DGraph<'a, T, D> {}

impl<'a, T, D: Direction>  IntoNeighbors for Grid2DGraph<'a, T, D> {
    type Neighbors = std::vec::IntoIter<Point2D>;

    fn neighbors(self, a: Self::NodeId) -> Self::Neighbors {
        D::iter()
            .map(move |dir| a + dir.delta())
            .filter(|neighbour| self.grid.rect().contains(*neighbour))
            .collect::<Vec<_>>()
            .into_iter()
    }
}

impl<'a, T, D: Direction>  Visitable for Grid2DGraph<'a, T, D> {
    type Map = HashSet<Point2D>;

    fn visit_map(self: &Self) -> Self::Map {
        HashSet::default()
    }

    fn reset_map(self: &Self, map: &mut Self::Map) {
        map.clear();
    }
}

pub struct Grid2DGraphEdgeRef<'a, T>(
    (Point2D, &'a T),
    (Point2D, &'a T)
);

impl<'a, T> Grid2DGraphEdgeRef<'a, T> {
    pub fn source_element(&self) -> &'a T {
        self.0.1
    }

    pub fn target_element(&self) -> &'a T {
        self.1.1
    }
}

impl<'a, T> Clone for Grid2DGraphEdgeRef<'a, T> {
    fn clone(&self) -> Self {
        Self(self.0, self.1)
    }
}

impl<'a, T> Copy for Grid2DGraphEdgeRef<'a, T> {}

impl<'a, T> EdgeRef for Grid2DGraphEdgeRef<'a, T> {
    type NodeId = Point2D;
    type EdgeId = (Point2D, Point2D);
    type Weight = usize;

    fn source(&self) -> Self::NodeId {
        self.0.0
    }

    fn target(&self) -> Self::NodeId {
        self.1.0
    }

    fn weight(&self) -> &Self::Weight {
        &1
    }

    fn id(&self) -> Self::EdgeId {
        (self.source(), self.target())
    }
}

impl<'a, T, D: Direction> IntoEdgeReferences for Grid2DGraph<'a, T, D> {
    type EdgeRef = Grid2DGraphEdgeRef<'a, T>;
    type EdgeReferences = std::vec::IntoIter<Grid2DGraphEdgeRef<'a, T>>;

    fn edge_references(self) -> Self::EdgeReferences {
        self.grid.point_iter()
            .flat_map(move |point| {
                let element = self.grid.get(point).unwrap();

                self.grid.element_neighbours::<D>(point)
                    .map(move |(edge_element, edge_point)| {
                        Grid2DGraphEdgeRef(
                            (point, element),
                            (edge_point, edge_element)
                        )
                    })
            })
            .collect::<Vec<_>>()
            .into_iter()
    }
}

impl<'a, T, D: Direction>  IntoEdges for Grid2DGraph<'a, T, D> {
    type Edges = std::vec::IntoIter<Grid2DGraphEdgeRef<'a, T>>;

    fn edges(self, point: Self::NodeId) -> Self::Edges {
        let element = self.grid.get(point).unwrap();

        self.grid.element_neighbours::<D>(point)
            .map(move |(edge_element, edge_point)| {
                Grid2DGraphEdgeRef(
                    (point, element),
                    (edge_point, edge_element)
                )
            })
            .collect::<Vec<_>>()
            .into_iter()
    }
}

impl<T> Grid2D<T> {
    pub fn graph<D: Direction>(&self) -> Grid2DGraph<'_, T, D> {
        Grid2DGraph::new(self)
    }
}

#[derive(Default)]
pub struct Grid2DParser<T> {
    pub _element_type: PhantomData<T>
}

impl<T: TryFrom<char> + Display> InputParser for Grid2DParser<T>
where <T as TryFrom<char>>::Error: std::fmt::Debug
{
    type Output = Grid2D<T>;

    fn parse_input(&self, input: &str) -> anyhow::Result<Self::Output> {
        let lines: Vec<&str> = input.lines().collect();
        let height = lines.len() as isize;
        let width = lines.get(0).context("At least one line of input")?.len() as isize;

        let elements: Vec<T> = lines.iter()
            .flat_map(|line| line.chars())
            .map(|chr| T::try_from(chr).ok().context("Input is all valid characters"))
            .collect::<anyhow::Result<Vec<T>>>()?;

        assert_eq!(width * height, elements.len() as isize);

        Ok(Grid2D::<T> {
            elements,
            width,
            height
        })
    }
}

#[derive(Default)]
pub struct Grid2DWhitespaceParser<T: FromStr> {
    pub _element_type: PhantomData<T>
}

impl<T: FromStr> Grid2DWhitespaceParser<T>
where <T as FromStr>::Err: Debug
{
    fn parse_line(line: &str) -> impl Iterator<Item = T> {
        line.split_whitespace()
            .map(|token| T::from_str(token).expect("Parse item okay"))
    }
}

impl<T: FromStr + Display> InputParser for Grid2DWhitespaceParser<T>
where <T as FromStr>::Err: Debug
{
    type Output = Grid2D<T>;

    fn parse_input(&self, input: &str) -> anyhow::Result<Self::Output> {
        let grid_lines: Vec<Vec<T>> = input.lines()
            .map(|line| Self::parse_line(line).collect())
            .collect();

        let height = grid_lines.len() as isize;
        let width = grid_lines.get(0).context("At least one line of input")?.len() as isize;
        let elements = grid_lines.into_iter().flatten().collect();

        Ok(Self::Output {
            elements,
            width,
            height
        })
    }
}

#[cfg(test)]
mod test {
    use petgraph::algo::dijkstra;
    use petgraph::prelude::EdgeRef;
    use petgraph::visit::EdgeFiltered;
    use super::{CardinalDirection, Direction, Grid2DParser, InputParser, OrdinalDirection, Point2D};

    const TEST_GRID: &'static str ="..@@.@@@@.\n\
                                    @@@.@.@.@@\n\
                                    @@@@@.@.@@\n\
                                    @.@@@@..@.\n\
                                    @@.@@@@.@@\n\
                                    .@@@@@@@.@\n\
                                    .@.@.@.@@@\n\
                                    @.@@@.@@@@\n\
                                    .@@@@@@@@.\n\
                                    @.@.@@@.@.";

    const TEST_GRID_PATH: &'static str ="....\n\
                                         @@@.\n\
                                         ....\n\
                                         .@@@";


    #[derive(Clone, Copy, PartialEq, Debug, Default)]
    enum TestCell {
        #[default]
        Off,
        On,
    }

    impl TryFrom<char> for TestCell {
        type Error = ();

        fn try_from(value: char) -> Result<Self, Self::Error> {
            match value {
                '.' => Ok(TestCell::Off),
                '@' => Ok(TestCell::On),
                _ => Err(())
            }
        }
    }

    impl std::fmt::Display for TestCell {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            let chr = match self {
                TestCell::Off => '.',
                TestCell::On => '@',
            };

            write!(f,"{chr}")
        }
    }

    #[test]
    fn test_parser_grid() {
        let grid = Grid2DParser::<TestCell>::default().parse_input(TEST_GRID).unwrap();
        assert_eq!(grid.width, 10);
        assert_eq!(grid.height, 10);
        assert_eq!(grid.get(Point2D::new(0, 0)).cloned(), Some(TestCell::Off));
        assert_eq!(grid.get(Point2D::new(1, 0)).cloned(), Some(TestCell::Off));
        assert_eq!(grid.get(Point2D::new(2, 0)).cloned(), Some(TestCell::On));
        assert_eq!(grid.get(Point2D::new(3, 0)).cloned(), Some(TestCell::On));
        assert_eq!(grid.get(Point2D::new(4, 0)).cloned(), Some(TestCell::Off));
        assert_eq!(grid.get(Point2D::new(5, 0)).cloned(), Some(TestCell::On));
        assert_eq!(grid.get(Point2D::new(6, 0)).cloned(), Some(TestCell::On));
        assert_eq!(grid.get(Point2D::new(7, 0)).cloned(), Some(TestCell::On));
        assert_eq!(grid.get(Point2D::new(8, 0)).cloned(), Some(TestCell::On));
        assert_eq!(grid.get(Point2D::new(9, 0)).cloned(), Some(TestCell::Off));
    }

    #[test]
    fn test_grid_bounds() {
        let grid = Grid2DParser::<TestCell>::default().parse_input(TEST_GRID).unwrap();
        assert_eq!(grid.get(Point2D::new(-1, 0)), None);
        assert_eq!(grid.get(Point2D::new(10, 0)), None);
        assert_eq!(grid.get(Point2D::new(0, -1)), None);
        assert_eq!(grid.get(Point2D::new(0, 10)), None);
        assert_eq!(grid.get(Point2D::new(10, 10)), None);
        assert_eq!(grid.get(Point2D::new(-1, -1)), None);

        assert!(grid.get(Point2D::new(0, 0)).is_some());
        assert!(grid.get(Point2D::new(0, 9)).is_some());
        assert!(grid.get(Point2D::new(9, 0)).is_some());
        assert!(grid.get(Point2D::new(9, 9)).is_some());
    }

    #[test]
    fn test_grid_display() {
        let grid = Grid2DParser::<TestCell>::default().parse_input(TEST_GRID).unwrap();
        let grid_display = format!("{grid}");

        // -1 for expected trailing new line on display
        assert_eq!(TEST_GRID, &grid_display[..grid_display.len()-1])
    }

    #[test]
    fn test_neighbours_cardinal() {
        let grid = Grid2DParser::<TestCell>::default().parse_input(TEST_GRID).unwrap();
        let test_point = Point2D::new(1, 1);
        let mut neighbours = grid.point_neighbours::<CardinalDirection>(test_point);
        assert_eq!(neighbours.next(), Some(test_point + CardinalDirection::N.delta()));
        assert_eq!(neighbours.next(), Some(test_point + CardinalDirection::E.delta()));
        assert_eq!(neighbours.next(), Some(test_point + CardinalDirection::S.delta()));
        assert_eq!(neighbours.next(), Some(test_point + CardinalDirection::W.delta()));
        assert_eq!(neighbours.next(), None);
    }

    #[test]
    fn test_neighbours_ordinal() {
        let grid = Grid2DParser::<TestCell>::default().parse_input(TEST_GRID).unwrap();
        let test_point = Point2D::new(1, 1);
        let mut neighbours = grid.point_neighbours::<OrdinalDirection>(test_point);
        assert_eq!(neighbours.next(), Some(test_point + OrdinalDirection::N.delta()));
        assert_eq!(neighbours.next(), Some(test_point + OrdinalDirection::NE.delta()));
        assert_eq!(neighbours.next(), Some(test_point + OrdinalDirection::E.delta()));
        assert_eq!(neighbours.next(), Some(test_point + OrdinalDirection::SE.delta()));
        assert_eq!(neighbours.next(), Some(test_point + OrdinalDirection::S.delta()));
        assert_eq!(neighbours.next(), Some(test_point + OrdinalDirection::SW.delta()));
        assert_eq!(neighbours.next(), Some(test_point + OrdinalDirection::W.delta()));
        assert_eq!(neighbours.next(), Some(test_point + OrdinalDirection::NW.delta()));
        assert_eq!(neighbours.next(), None);
    }

    #[test]
    fn test_neighbours_boundary_top_left() {
        let grid = Grid2DParser::<TestCell>::default().parse_input(TEST_GRID).unwrap();
        let test_point = Point2D::new(0, 0);
        let mut neighbours = grid.point_neighbours::<CardinalDirection>(test_point);
        assert_eq!(neighbours.next(), Some(test_point + CardinalDirection::E.delta()));
        assert_eq!(neighbours.next(), Some(test_point + CardinalDirection::S.delta()));
        assert_eq!(neighbours.next(), None);
    }

    #[test]
    fn test_neighbours_boundary_bottom_right() {
        let grid = Grid2DParser::<TestCell>::default().parse_input(TEST_GRID).unwrap();
        let test_point = Point2D::new(9, 9);
        let mut neighbours = grid.point_neighbours::<CardinalDirection>(test_point);
        assert_eq!(neighbours.next(), Some(test_point + CardinalDirection::N.delta()));
        assert_eq!(neighbours.next(), Some(test_point + CardinalDirection::W.delta()));
        assert_eq!(neighbours.next(), None);
    }

    #[test]
    fn test_neighbours_boundary_edge() {
        let grid = Grid2DParser::<TestCell>::default().parse_input(TEST_GRID).unwrap();
        let test_point = Point2D::new(5, 9);
        let mut neighbours = grid.point_neighbours::<CardinalDirection>(test_point);
        assert_eq!(neighbours.next(), Some(test_point + CardinalDirection::N.delta()));
        assert_eq!(neighbours.next(), Some(test_point + CardinalDirection::E.delta()));
        assert_eq!(neighbours.next(), Some(test_point + CardinalDirection::W.delta()));
        assert_eq!(neighbours.next(), None);
    }

    #[test]
    fn test_grid_as_graph() {
        let grid = Grid2DParser::<TestCell>::default().parse_input(TEST_GRID_PATH).unwrap();
        let start = Point2D::new(0, 0);
        let end = Point2D::new(0, 3);

        let graph = EdgeFiltered::from_fn(
            grid.graph::<CardinalDirection>(),
            |edge| *edge.target_element() == TestCell::Off
        );

        let mut path = dijkstra(
            &graph,
            start,
            Some(end),
            |edge| *edge.weight()
        );

        assert_eq!(path.remove(&Point2D::new(0,0)), Some(0));
        assert_eq!(path.remove(&Point2D::new(1,0)), Some(1));
        assert_eq!(path.remove(&Point2D::new(2,0)), Some(2));
        assert_eq!(path.remove(&Point2D::new(3,0)), Some(3));

        assert_eq!(path.remove(&Point2D::new(3,1)), Some(4));

        assert_eq!(path.remove(&Point2D::new(3,2)), Some(5));
        assert_eq!(path.remove(&Point2D::new(2,2)), Some(6));
        assert_eq!(path.remove(&Point2D::new(1,2)), Some(7));
        assert_eq!(path.remove(&Point2D::new(0,2)), Some(8));

        assert_eq!(path.remove(&Point2D::new(0,3)), Some(9));

        assert_eq!(path.len(), 0);
    }
}