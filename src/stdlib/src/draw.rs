//! # GPU Drawing Functions
//! ## Authors
//! * © Stephen Marz - 10 October 2026

use crate::{
    error::Error,
    fs::{FileDescriptor, IoResult, Seek, SeekFrom, Write},
};
use alloc::vec::Vec;

/// Terminal bitmap font
pub static TERMINAL_FONT: &[u8] = include_bytes!("terminal.fnt");

/// The result of a drawing operation.
///
/// Composes [`core::result::Result`] with [`crate::error::Error`].
pub type DrawResult<T> = Result<T, Error>;

/// Represent one single point (x, y)
#[repr(C)]
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct Point {
    /// The left coordinate
    pub x: u32,
    /// The top coordinate
    pub y: u32,
}
impl Point {
    pub const fn new(x: u32, y: u32) -> Self {
        Self { x, y }
    }
    pub fn get_row(&self) -> u32 {
        self.y
    }
    pub fn get_height(&self) -> u32 {
        self.y
    }
    /// Get the offset (x, y)
    ///
    /// The `usize` data type is widely used for offsets,
    /// so this function helps quickly convert the Point.
    pub fn get_offset(&self) -> (usize, usize) {
        (self.get_col() as usize, self.get_row() as usize)
    }
    pub fn get_col(&self) -> u32 {
        self.x
    }
    pub fn get_width(&self) -> u32 {
        self.x
    }
    /// Move the Point to the (x,y) location
    pub fn move_to(&mut self, x: u32, y: u32) {
        self.x = x;
        self.y = y;
    }
    pub fn move_x(&mut self, x: u32) {
        self.move_to(x, self.y);
    }
    pub fn move_y(&mut self, y: u32) {
        self.move_to(self.x, y);
    }
    /// Add an (x,y) offset to the [`Point`]
    pub fn offset_to(&mut self, x: i32, y: i32) {
        if x < 0 {
            self.x = self.x.saturating_sub_signed(x);
        } else {
            self.x = self.x.saturating_add_signed(x);
        }
        if y < 0 {
            self.y = self.y.saturating_sub_signed(y);
        } else {
            self.y = self.y.saturating_add_signed(y);
        }
    }
    pub fn offset_x(&mut self, x: i32) {
        if x < 0 {
            self.x = self.x.saturating_sub_signed(x);
        } else {
            self.x = self.x.saturating_add_signed(x);
        }
    }
    pub fn offset_y(&mut self, y: i32) {
        if y < 0 {
            self.y = self.y.saturating_sub_signed(y);
        } else {
            self.y = self.y.saturating_add_signed(y);
        }
    }
    /// Calculate the cartesian distance between this and another point.
    pub fn idistance(&self, to: &Point) -> u32 {
        self.distance(to) as u32
    }
    /// Calculate the cartesian distance between this and another point.
    pub fn distance(&self, to: &Point) -> f64 {
        let height = to.x.abs_diff(self.x) as f64;
        let width = to.y.abs_diff(self.y) as f64;
        let prod = height * height + width * width;
        fsqrt_d(prod)
    }
}
impl core::ops::Sub for Point {
    type Output = Point;
    fn sub(self, rhs: Self) -> Self::Output {
        Self::new(self.x.saturating_sub(rhs.x), self.y.saturating_sub(rhs.y))
    }
}
impl core::ops::SubAssign for Point {
    fn sub_assign(&mut self, rhs: Self) {
        self.x = self.x.saturating_sub(rhs.x);
        self.y = self.y.saturating_sub(rhs.y);
    }
}
impl core::ops::Add for Point {
    type Output = Point;
    fn add(self, rhs: Self) -> Self::Output {
        Self::new(self.x + rhs.x, self.y + rhs.y)
    }
}
impl core::ops::AddAssign for Point {
    fn add_assign(&mut self, rhs: Self) {
        self.x += rhs.x;
        self.y += rhs.y;
    }
}
impl core::ops::Mul for Point {
    type Output = Point;
    fn mul(self, rhs: Self) -> Self::Output {
        Self::new(self.x * rhs.x, self.y * rhs.y)
    }
}
impl core::ops::MulAssign for Point {
    fn mul_assign(&mut self, rhs: Self) {
        self.x *= rhs.x;
        self.y *= rhs.y;
    }
}
impl core::ops::Div for Point {
    type Output = Point;
    fn div(self, rhs: Self) -> Self::Output {
        Self::new(self.x.saturating_div(rhs.x), self.y.saturating_div(rhs.y))
    }
}
impl core::ops::DivAssign for Point {
    fn div_assign(&mut self, rhs: Self) {
        self.x = self.x.saturating_div(rhs.x);
        self.y = self.y.saturating_div(rhs.y);
    }
}
impl core::ops::Neg for Point {
    type Output = Point;
    fn neg(self) -> Self::Output {
        Self::new(self.x.wrapping_neg(), self.y.wrapping_neg())
    }
}

/// A Pixel in RGBA format.
#[repr(C)]
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct Pixel {
    /// Red
    pub r: u8,
    /// Green
    pub g: u8,
    /// Blue
    pub b: u8,
    /// Alpha
    pub a: u8,
}
impl Pixel {
    /// Create a new [`Pixel`] with given `r`, `g`, `b`, `a` colors.
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
    /// Create a new [`Pixel`] from a `[u8;4]` slice.
    pub const fn from_slice(s: [u8; 4]) -> Self {
        let [r, g, b, a] = s;
        Self { r, g, b, a }
    }
    /// Create a new [`Pixel`] from a single `u32` value.
    pub const fn from_u32(v: u32) -> Self {
        Self::from_slice(v.to_le_bytes())
    }
    /// Get the [`Pixel`] as a `u32` integer in little endian.
    pub const fn as_u32(&self) -> u32 {
        let bytes = [self.r, self.g, self.b, self.a];
        u32::from_le_bytes(bytes)
    }
}

/// Represents a framebuffer that can be transferred to GPU
pub struct Framebuffer {
    pixels: Vec<Pixel>,
    width: usize,
}
impl Framebuffer {
    /// # Create a new framebuffer with default [`Pixel`] values.
    /// ## Arguments
    /// * `width` the width of the framebuffer in pixels (number of columns).
    /// * `height` the height of the framebuffer in pixels (number of rows).
    pub fn new(width: usize, height: usize) -> Self {
        Self::new_with(width, height, Pixel::default())
    }
    /// # Create a new framebuffer with passed [`Pixel`] value for all pixels.
    /// ## Arguments
    /// * `width` the width of the framebuffer in pixels (number of columns).
    /// * `height` the height of the framebuffer in pixels (number of rows).
    /// * `pixel` the pixel color to set all pixels in the framebuffer.
    pub fn new_with(width: usize, height: usize, pixel: Pixel) -> Self {
        debug_assert!(width != 0, "width is 0");
        debug_assert!(height != 0, "height is 0");
        Self {
            pixels: vec![pixel; width * height],
            width,
        }
    }
    /// # Get the number of pixels in this framebuffer
    pub fn len(&self) -> usize {
        self.pixels.len()
    }
    /// Is this an empty framebuffer?
    pub fn is_empty(&self) -> bool {
        self.pixels.is_empty()
    }
    /// # Get the number of Pixel rows
    pub fn num_rows(&self) -> usize {
        self.pixels.len() / self.num_cols()
    }
    /// # Alias for [`Self::num_rows`]
    pub fn get_height(&self) -> usize {
        self.num_rows()
    }
    /// # Get the number of Pixel columns
    pub fn num_cols(&self) -> usize {
        self.width
    }
    /// # Alias for [`Self::num_cols`]
    pub fn get_width(&self) -> usize {
        self.num_cols()
    }
    /// # Convert an index into the row value
    pub fn index_to_row(&self, index: usize) -> usize {
        index / self.num_cols()
    }
    /// # Convert an index into the column value
    pub fn index_to_col(&self, index: usize) -> usize {
        index % self.num_cols()
    }
    /// # Convert an index into a `(row, col)`.
    pub fn index_to_row_col(&self, index: usize) -> (usize, usize) {
        (self.index_to_row(index), self.index_to_col(index))
    }
    /// # Get an iterator of the [`Pixel`] within the framebuffer
    ///
    /// The framebuffer is in *row-major*, so the first iteration is the
    /// upper-left corner, followed by the upper corner with left + 1 (next) [`Pixel`].
    pub fn iter(&self) -> impl Iterator<Item = &'_ Pixel> {
        self.pixels.iter()
    }
    /// # Get an iterator of mutable [`Pixel`] within the framebuffer
    ///
    /// The framebuffer is in *row-major*, so the first iteration is the
    /// upper-left corner, followed by the upper corner with left + 1 (next) [`Pixel`].
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &'_ mut Pixel> {
        self.pixels.iter_mut()
    }
    /// # Get an iterator of the framebuffer as bytes (`u8`)
    pub fn bytes(&self) -> impl Iterator<Item = &u8> {
        self.as_bytes().iter()
    }
    /// # Get an iterator of the framebuffer as mutable bytes (`u8`)
    pub fn bytes_mut(&mut self) -> impl Iterator<Item = &mut u8> {
        self.as_bytes_mut().iter_mut()
    }
    /// # Get the framebuffer as a reference array of bytes
    pub fn as_bytes(&self) -> &[u8] {
        let p = core::ptr::slice_from_raw_parts(
            self.as_ref() as *const [Pixel] as *const u8,
            self.len(),
        );
        unsafe { p.as_ref_unchecked() }
    }
    /// # Get the framebuffer as a mutable array of bytes
    pub fn as_bytes_mut(&mut self) -> &mut [u8] {
        let p = core::ptr::slice_from_raw_parts_mut(
            self.as_mut() as *mut [Pixel] as *mut u8,
            self.len(),
        );
        unsafe { p.as_mut_unchecked() }
    }
    /// # Get the slices given by [`Rectangle`]
    pub fn as_bytes_rect(&self, rect: &Rectangle) -> &[u8] {
        let start = rect.get_top() as usize * self.width + rect.get_left() as usize;
        let end = rect.get_bottom() as usize * self.width + rect.get_right() as usize;
        let p = unsafe {
            core::ptr::slice_from_raw_parts(
                (self.as_ref() as *const [Pixel] as *mut u8).add(start * size_of::<Pixel>()),
                end.saturating_sub(start) * size_of::<Pixel>(),
            )
        };
        unsafe { p.as_ref_unchecked() }
    }
    /// # Get the slices given by [`Rectangle`]
    pub fn as_bytes_rect_mut(&mut self, rect: &Rectangle) -> &mut [u8] {
        let start = rect.get_top() as usize * self.width + rect.get_left() as usize;
        let end = rect.get_bottom() as usize * self.width + rect.get_right() as usize;
        let p = unsafe {
            core::ptr::slice_from_raw_parts_mut(
                (self.as_mut() as *mut [Pixel] as *mut u8).add(start * size_of::<Pixel>()),
                end.saturating_sub(start) * size_of::<Pixel>(),
            )
        };
        unsafe { p.as_mut_unchecked() }
    }
    /// # Get the size of this [`Framebuffer`] in bytes.
    pub fn size(&self) -> usize {
        self.len() * size_of::<Pixel>()
    }
    /// # Check if the given `row` and `col` fit within this framebuffer.
    pub fn contains(&self, row: usize, col: usize) -> bool {
        row < self.num_rows() && col < self.num_cols()
    }
    /// # Get a slice of pixels
    /// ## Arguments
    /// * `from` the starting pixel index
    /// * `to` the ending pixel index
    pub fn as_slice_ref(&self, from: usize, to: usize) -> &[Pixel] {
        &self.pixels[from..to]
    }
    /// # Get a mutable slice of pixels
    /// ## Arguments
    /// * `from` the starting pixel index
    /// * `to` the ending pixel index
    pub fn as_slice_mut(&mut self, from: usize, to: usize) -> &mut [Pixel] {
        &mut self.pixels[from..to]
    }
    /// # Get a pixel reference at (`row`, `col`)
    /// ## Arguments
    /// * `row` the row
    /// * `col` the column
    /// ## Returns
    /// * Some(&Pixel) a reference to the Pixel
    /// * None the row or column were out of bounds
    pub fn get_pixel(&self, row: usize, col: usize) -> Option<&Pixel> {
        if !self.contains(row, col) {
            return None;
        }
        Some(&self.pixels[row * self.width + col])
    }
    /// # Get a mutable pixel reference at (`row`, `col`)
    /// ## Arguments
    /// * `row` the row
    /// * `col` the column
    /// ## Returns
    /// * Some(&Pixel) a reference to the Pixel
    /// * None the row or column were out of bounds
    pub fn get_pixel_mut(&mut self, row: usize, col: usize) -> Option<&mut Pixel> {
        if !self.contains(row, col) {
            return None;
        }
        Some(&mut self.pixels[row * self.width + col])
    }
    /// # Set a pixel at (`row`, `col`)
    /// ## Arguments
    /// * `row` the row
    /// * `col` the column
    /// * `pixel` the pixel to set at (row, col)
    pub fn set_pixel(&mut self, row: usize, col: usize, pixel: Pixel) {
        *self.get_pixel_mut(row, col).expect("could not get pixel") = pixel;
    }

    /// # Copy this framebuffer into a slice of bytes.
    /// ## Arguments
    /// * `start` the starting byte index in this framebuffer
    /// * `to` the destination slice of bytes to write
    /// ## Returns
    /// * The number of bytes copied to the destination buffer
    pub fn copy_to(&self, start: usize, to: &mut [u8]) -> usize {
        let from_len = self.size().saturating_sub(start);
        let num_bytes = if to.len() > from_len {
            from_len
        } else {
            to.len()
        };
        let from = self.as_bytes();
        to[..num_bytes].copy_from_slice(&from[start..start + num_bytes]);
        num_bytes
    }
    /// # Copy a slice of bytes into this framebuffer.
    /// ## Arguments
    /// * `start` the starting byte index in this framebuffer
    /// * `from` the source slice of bytes to write
    /// ## Returns
    /// * The number of bytes copied from `from` into this framebuffer
    pub fn copy_from(&mut self, start: usize, from: &[u8]) -> usize {
        let dest_len = self.size().saturating_sub(start);
        let num_bytes = if from.len() > dest_len {
            from.len()
        } else {
            dest_len
        };
        let to = self.as_bytes_mut();
        to[start..start + num_bytes].copy_from_slice(&from[..num_bytes]);
        num_bytes
    }

    /// # Write the framebuffer to the passed stream.
    /// ## Arguments
    /// * `stream` - a stream that implements both [`crate::fs::Write`] and [`crate::fs::Seek`]
    /// * `rect` - a bounding box of the pixels that need to be transferred
    /// ## Returns
    /// * [`crate::fs::IoResult::Err`] - the error
    /// * [`crate::fs::IoResult::Ok`] - the number of bytes written to the stream
    pub fn write_to_stream<S>(&self, stream: &mut S, rect: Rectangle) -> crate::fs::IoResult<usize>
    where
        S: crate::fs::Write + crate::fs::Seek,
    {
        let fb_bytes = self.as_bytes_rect(&rect);
        let seek_to = tx_offset(rect.get_top(), rect.get_left(), self.get_width());
        stream.seek(crate::fs::SeekFrom::Start(seek_to))?;
        stream.write_all(fb_bytes)
    }
    /// # Write the framebuffer to the passed stream and flush it.
    /// ## Arguments
    /// * `stream` - a stream that implements both [`crate::fs::Write`] and [`crate::fs::Seek`]
    /// * `rect` - a bounding box of the pixels that need to be transferred
    /// ## Returns
    /// * [`crate::fs::IoResult::Err`] - the error
    /// * [`crate::fs::IoResult::Ok`] - the number of bytes written to the stream
    pub fn write_to_stream_now<S>(
        &self,
        stream: &mut S,
        rect: Rectangle,
    ) -> crate::fs::IoResult<usize>
    where
        S: crate::fs::Write + crate::fs::Seek + crate::fs::Flush,
    {
        let fb_bytes = self.as_bytes_rect(&rect);
        let seek_to = tx_offset(rect.get_top(), rect.get_left(), self.get_width());
        stream.seek(crate::fs::SeekFrom::Start(seek_to))?;
        let x = stream.write_all(fb_bytes)?;
        stream.flush().map(|_| x)
    }

    /// # Write the entire framebuffer to the stream
    pub fn write_all_to_stream<S>(&self, stream: &mut S) -> crate::fs::IoResult<usize>
    where
        S: crate::fs::Write + crate::fs::Seek,
    {
        let rect = Rectangle::new(0, 0, self.get_width() as u32, self.get_height() as u32);
        self.write_to_stream(stream, rect)
    }

    /// # Write and flush the framebuffer to the screen
    pub fn write_all_to_stream_now<S>(&self, stream: &mut S) -> crate::fs::IoResult<usize>
    where
        S: crate::fs::Write + crate::fs::Seek + crate::fs::Flush,
    {
        let x = self.write_all_to_stream(stream)?;
        stream.flush().map(|_| x)
    }

    /// # Draw a filled rectangle
    /// ## Arguments
    /// * `rect` - the rectangle box to draw
    /// * `fill` - the color to fill the rectangle
    /// ## Returns
    /// * [`Rectangle`] - the redraw bounds
    pub fn draw_filled_rect(&mut self, rect: Rectangle, fill: Pixel) -> Rectangle {
        fill_rect(self, rect, fill).unwrap_or_default()
    }

    /// # Draw an outlined (stroked) rectangle
    /// ## Arguments
    /// * `rect` - the rectangle box to draw.
    /// * `color` - the color to draw.
    /// * `weight` - how thick the drawn lines are.
    /// ## Returns
    /// * [`Rectangle`] - the redraw bounds
    pub fn draw_outlined_rect(&mut self, rect: Rectangle, color: Pixel, weight: u32) -> Rectangle {
        stroke_rect(self, rect, color, weight).unwrap_or_default()
    }

    /// # Draw a line
    /// ## Arguments
    /// * `start` - the starting [`Point`]
    /// * `end` - the ending [`Point`]
    /// * `color` - the color to fill the line
    /// ## Returns
    /// * [`Rectangle`] - the bounding box of pixels modified for the line
    pub fn draw_line(&mut self, start: Point, end: Point, color: Pixel) -> Rectangle {
        draw_line(start, end, self, color).unwrap_or_default()
    }

    /// # Draw a single character
    /// ## Arguments
    /// * `c` - the character to draw
    /// * `start` - where to draw the character
    /// * `font` - the foreground and background colors
    /// ## Returns
    /// * [`Rectangle`] - the bounding box of the drawn character
    pub fn draw_char(&mut self, c: char, start: Point, font: Font) -> Rectangle {
        draw_char(c as u8, start.get_row(), start.get_col(), self, &font).unwrap_or_default()
    }

    /// # Draw a string of characters
    /// ## Arguments
    /// * `s` - the string of characters to draw
    /// * `start` - the starting point to draw the string
    /// * `font` - the foreground and background colors
    /// ## Returns
    /// * [`Rectangle`] - the bounding box of the string
    /// ## Important
    /// This function will *wrap*, meaning if it draws too far to the right, it will
    /// wrap back to the left. The `start.y` coordinate is where it will wrap to, making
    /// it a box. The returned bounding box takes wrapping into account.
    pub fn draw_str(&mut self, s: &str, start: Point, font: Font) -> Rectangle {
        draw_str(s, start.get_row(), start.get_col(), self, &font).unwrap_or_default()
    }

    /// # Clear the screen with the given color
    pub fn clear(&mut self, fill: Pixel) {
        let rect = Rectangle::new(0, 0, self.get_width() as u32, self.get_height() as u32);
        self.draw_filled_rect(rect, fill);
    }
}
impl core::convert::AsRef<[Pixel]> for Framebuffer {
    fn as_ref(&self) -> &[Pixel] {
        &self.pixels
    }
}
impl core::convert::AsMut<[Pixel]> for Framebuffer {
    fn as_mut(&mut self) -> &mut [Pixel] {
        &mut self.pixels
    }
}
impl core::ops::Index<usize> for Framebuffer {
    type Output = Pixel;
    fn index(&self, index: usize) -> &Self::Output {
        &self.pixels[index]
    }
}
impl core::ops::IndexMut<usize> for Framebuffer {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.pixels[index]
    }
}

/// # A primitive rectangle in (x, y, width, height) format
#[repr(C)]
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct Rectangle {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}
impl Rectangle {
    /// # Construct a new [`Rectangle`]
    /// ## Arguments
    /// * `x` the left most coordinate
    /// * `y` the upper most coordinate
    /// * `width` the width of the rectangle (columns)
    /// * `height` the height of the rectangle (rows)
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
    /// # Construct a new [`Rectangle`] with dimensions (`x1`, `y1`), (`x2`, `y2`)
    /// ## Arguments
    /// * `x1` the left most coordinate
    /// * `y1` the top most coordinate
    /// * `x2` the right most coordinate
    /// * `y2` the bottom most coordinate
    pub const fn new_dim(x1: u32, y1: u32, x2: u32, y2: u32) -> Self {
        Self {
            x: x1,
            y: y1,
            width: x2.saturating_sub(x1),
            height: y2.saturating_sub(y1),
        }
    }
    /// # Get the area of this rectangle
    pub fn get_area(&self) -> u32 {
        self.width * self.height
    }
    /// # Get the perimeter of this rectangle
    pub fn get_perimeter(&self) -> u32 {
        2 * self.width + 2 * self.height
    }
    pub fn get_left(&self) -> u32 {
        self.x
    }
    pub fn get_right(&self) -> u32 {
        self.x + self.width
    }
    pub fn get_top(&self) -> u32 {
        self.y
    }
    pub fn get_bottom(&self) -> u32 {
        self.y + self.height
    }
    pub fn get_dim(&self) -> (u32, u32, u32, u32) {
        (
            self.get_left(),
            self.get_top(),
            self.get_right(),
            self.get_bottom(),
        )
    }
}

/// # Make a filled rectangle
///
/// ## Arguments
///
/// * `screen_width` the width of the full drawing surface.
/// * `screen_height` the height of the full drawing surface.
/// * `buffer` the pixel buffer.
/// * `rect` the rectangle coordinates to draw.
/// * `fill` the color to fill the rectangle.
///
/// ## Returns
///
/// A bounding box of the drawn rectangle.
pub fn fill_rect(
    framebuffer: &mut Framebuffer,
    rect: Rectangle,
    fill: Pixel,
) -> DrawResult<Rectangle> {
    let width = framebuffer.num_cols();
    let height = framebuffer.num_rows();
    let top = rect.y as usize;
    let bottom = (rect.y + rect.height) as usize;
    let bottom = if bottom > height { height } else { bottom };
    let left = rect.x as usize;
    let right = (rect.x + rect.width) as usize;
    let right = if right > width { width } else { right };

    for row in top..bottom {
        for col in left..right {
            let pixel_loc = row * width + col;
            if pixel_loc >= framebuffer.len() {
                return DrawResult::Err(Error::WriteOutOfBounds);
            }
            framebuffer[pixel_loc] = fill;
        }
    }
    DrawResult::Ok(Rectangle::new_dim(
        left as u32,
        top as u32,
        right as u32,
        bottom as u32,
    ))
}

/// # Make an unfilled rectangle
///
/// ## Arguments
///
/// * `screen_width` the width of the full drawing surface.
/// * `screen_height` the height of the full drawing surface.
/// * `buffer` the pixel buffer.
/// * `rect` the rectangle coordinates to draw.
/// * `line_color` the color of the lines of the rectangle to draw.
/// * `line_size` the thickness of the lines of the rectangle to draw.
///
/// ## Returns
///
/// Returns a [`Rectangle`] which is the bounding box of the pixels that need
/// to be redrawn to show the unfilled rectangle.
pub fn stroke_rect(
    framebuffer: &mut Framebuffer,
    rect: Rectangle,
    line_color: Pixel,
    line_size: u32,
) -> DrawResult<Rectangle> {
    // Top
    let r = Rectangle::new(rect.x, rect.y, rect.width, line_size);
    fill_rect(framebuffer, r, line_color)?;

    // Bottom
    let r = Rectangle::new(rect.x, rect.height + rect.y, rect.width, line_size);
    fill_rect(framebuffer, r, line_color)?;

    // Left
    let r = Rectangle::new(rect.x, rect.x, line_size, rect.height);
    fill_rect(framebuffer, r, line_color)?;

    // Right
    let r = Rectangle::new(
        rect.x + rect.width,
        rect.y,
        line_size,
        rect.height + line_size,
    );
    fill_rect(framebuffer, r, line_color)?;

    DrawResult::Ok(rect)
}

/// The font characteristics
#[derive(Debug, Clone)]
pub struct Font {
    /// The pixel color if it is part of the character.
    pub fgcolor: Pixel,
    /// The pixel color if it is not part of the character.
    pub bgcolor: Pixel,
    /// The number of pixels to stretch the character in height.
    pub height_scale: usize,
    /// The number of pixels to stretch the character in width.
    pub width_scale: usize,
}
impl Font {
    pub const fn new(
        fgcolor: Pixel,
        bgcolor: Pixel,
        height_scale: usize,
        width_scale: usize,
    ) -> Self {
        Self {
            fgcolor,
            bgcolor,
            height_scale,
            width_scale,
        }
    }
}

/// # Draw a character to the screen
///
/// ## Arguments
/// * `c` - the character to draw to the screen
/// * `row` - the top pixel row to draw to
/// * `col` - the left pixel column to draw to
/// * `framebuffer` - the framebuffer of pixels to draw to
/// * `fgcolor` - the foreground color for the character
/// * `bgcolor` - the background color for the character
/// * `height_scale` - the number of pixels to scale the character in height.
/// * `width_scale` - the number of pixels to scale the character in width.
///
/// ## Returns
///
/// Returns the bounding box of what was drawn to the screen.
pub fn draw_char(
    c: u8,
    row: u32,
    col: u32,
    framebuffer: &mut Framebuffer,
    font: &Font,
) -> DrawResult<Rectangle> {
    let pos = c as usize * 16;

    // 16 rows per character
    let row = (row as usize) * 16 * font.height_scale;
    // 8 cols per character
    let col = (col as usize) * 8 * font.width_scale;

    // Since we're indexing `framebuffer`, we need everything to be `usize`.
    let width = framebuffer.num_cols();

    // This assumes the font is exactly 8x16
    for i in 0..16 {
        // rows
        for j in 0..8 {
            // columns
            let color = if 0 == TERMINAL_FONT[pos + i] & (1 << j) {
                font.bgcolor
            } else {
                font.fgcolor
            };
            for k in 0..font.width_scale {
                for l in 0..font.height_scale {
                    let at = (row + i * font.height_scale + l) * width
                        + (col + j * font.width_scale + k);
                    if at >= framebuffer.len() {
                        return DrawResult::Err(Error::WriteOutOfBounds);
                    }
                    framebuffer[at] = color;
                }
            }
        }
    }
    let bounding_box = Rectangle::new(
        col as u32,
        row as u32,
        font.width_scale as u32,
        font.height_scale as u32,
    );
    DrawResult::Ok(bounding_box)
}

/// # Draw a string to the screen
pub fn draw_str(
    s: &str,
    start_row: u32,
    start_col: u32,
    framebuffer: &mut Framebuffer,
    font: &Font,
) -> DrawResult<Rectangle> {
    let mut r = start_row;
    let mut c = start_col;
    for &b in s.as_bytes() {
        draw_char(b, r, c, framebuffer, font)?;
        c += 1;
        if c >= framebuffer.num_cols() as u32 {
            // Wrap back to the next row and leftmost column
            r += 1;
            c = 0;
        }
    }

    let redraw = Rectangle::new(
        start_col * font.width_scale as u32 * 8,
        start_row * font.height_scale as u32 * 16,
        s.len() as u32 * 8 * font.width_scale as u32,
        16 * font.height_scale as u32,
    );
    DrawResult::Ok(redraw)
}

/// # Draw a line from (x1,y1) to (x2,y2)
///
/// ## Arguments
///
/// `x1` the starting column of the line.
/// `y1` the starting row of the line.
/// `x2` the ending column of the line.
/// `y2` the ending row of the line.
/// `screen_width` the width of the drawing surface (for wrapping).
/// `framebuffer` the pixel array to draw the line
/// `color` the pixel color of the line
pub fn draw_line(
    start: Point,
    end: Point,
    framebuffer: &mut Framebuffer,
    color: Pixel,
) -> DrawResult<Rectangle> {
    let mut start_x = start.x as isize;
    let end_x = end.x as isize;
    let mut start_y = start.y as isize;
    let end_y = end.y as isize;
    let dx = end.x.abs_diff(start.x) as isize;
    let dy = -(end.y.abs_diff(start.y) as isize);
    let mut sx = 1_isize;
    let mut sy = 1_isize;

    if start.x >= end.x {
        sx = -1;
    }
    if start.y >= end.y {
        sy = -1;
    }

    let mut error = dx + dy;
    let screen_width = framebuffer.get_width();
    loop {
        let pixel_location = start_y as usize * screen_width + start_x as usize;
        if pixel_location >= framebuffer.len() {
            return DrawResult::Err(Error::WriteOutOfBounds);
        }
        framebuffer[pixel_location] = color;
        let e2 = 2 * error;
        if e2 >= dy {
            if start_x == end_x {
                break;
            }
            error += dy;
            start_x += sx;
        }
        if e2 <= dx {
            if start_y == end_y {
                break;
            }
            error += dx;
            start_y += sy;
        }
    }
    let redraw = Rectangle::new(start.x, start.y, start_x as u32, start_y as u32);
    DrawResult::Ok(redraw)
}

/// Calculate the *byte* offset for transferring to GPU.
pub const fn tx_offset(top: u32, left: u32, width: usize) -> usize {
    const SOFPIX: usize = size_of::<Pixel>() as usize;
    left as usize * SOFPIX + top as usize * width * SOFPIX
}

/// Transfer the framebuffer pixels given by the bounding box to the screen.
///
/// # Arguments
///
/// * `fb` - The open file descriptor to `/dev/fb`
/// * `con` - The open file descriptor to `/dev/fbcon`
/// * `framebuffer` - The memory framebuffer holding pixels
/// * `bb` - The redraw bounding box as a [`crate::draw::Rectangle`]
///
/// # Returns
///
/// `IoResult<usize>` with `usize` being the number of bytes written.
pub fn redraw(
    fb: &mut FileDescriptor,
    con: &mut FileDescriptor,
    framebuffer: &Framebuffer,
    bb: &Rectangle,
) -> IoResult<usize> {
    let first_byte = tx_offset(bb.get_top(), bb.get_left(), framebuffer.get_width());
    fb.seek(SeekFrom::Start(first_byte))?;
    let len = bb.get_area() as usize * size_of::<Pixel>();
    let bytes = framebuffer.as_bytes();
    fb.write(&bytes[first_byte..first_byte + len])?;
    let refresh_coordinates = [
        bb.get_left().to_le_bytes(),
        bb.get_top().to_le_bytes(),
        bb.width.to_le_bytes(),
        bb.height.to_le_bytes(),
    ];
    let refresh_slice = refresh_coordinates.as_flattened();
    con.write(refresh_slice)?;
    IoResult::Ok(len)
}

/// Returns the bounding box of one or more `Rectangle`s.
///
/// Expands to a chain of `union` calls, so the whole thing is a handful of
/// `min`/`max` instructions with no allocation and no loop. An empty
/// invocation does not match the pattern and is a compile-time error.
///
/// # Example
/// ```rust
///     let bb = bounding_box!(tile_a, tile_b, cursor);
///     println!("Bounding box: {:?}", bb);
/// ```
#[macro_export]
macro_rules! bounding_box {
    ($first:expr $(, $rest:expr)* $(,)?) => ({
        let mut min_left: u32 = ($first).get_left();
        let mut min_top: u32 = ($first).get_top();
        let mut max_right: u32 = ($first).get_right();
        let mut max_bottom: u32 = ($first).get_bottom();
        $(
            min_left = ($rest).get_left().min(min_left);
            min_top = ($rest).get_top().min(min_top);
            max_right = ($rest).get_right().max(max_right);
            max_bottom = ($rest).get_bottom().max(max_bottom);
        )*
        $crate::draw::Rectangle::new_dim(min_left, min_top, max_right, max_bottom)
    });
}

/// Returns the single-precision square root of the given value.
///
/// Rust does not expose RISC-V's `sqrt`, so manually run it here.
#[inline]
pub fn fsqrt_s(v: f32) -> f32 {
    let dr: f32;
    unsafe {
        core::arch::asm!("fsqrt.s {dest}, {src}", dest = out(freg) dr, src = in(freg) v);
    }
    dr
}

/// Returns the double-precision square root of the given value.
///
/// Rust does not expose RISC-V's `sqrt`, so manually run it here.
#[inline]
pub fn fsqrt_d(v: f64) -> f64 {
    let dr: f64;
    unsafe {
        core::arch::asm!("fsqrt.d {dest}, {src}", dest = out(freg) dr, src = in(freg) v);
    }
    dr
}

/// A 3x1 Vector
#[derive(Clone, Debug, Default)]
pub struct Vector([f32; 3]);
impl Vector {
    pub const X: usize = 0;
    pub const Y: usize = 1;
    pub const Z: usize = 2;
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self([x, y, z])
    }
    /// Normalize this vector
    pub fn normalize(&mut self) {
        let d = self[Self::X] * self[Self::X]
            + self[Self::Y] * self[Self::Y]
            + self[Self::Z] * self[Self::Z];
        let dr = fsqrt_s(d);
        if dr != 0.0 {
            self[Self::X] /= dr;
            self[Self::Y] /= dr;
            self[Self::Z] /= dr;
        }
    }
    /// Calculate dot product
    pub fn dot(&self, other: &Self) -> f32 {
        self[Self::X] * other[Self::X]
            + self[Self::Y] * other[Self::Y]
            + self[Self::Z] * other[Self::Z]
    }
    /// Calculate the cross product
    pub fn cross(&self, other: &Self) -> Self {
        let x = self[1] * other[2] - self[2] * other[1];
        let y = self[2] * other[0] - self[0] * other[2];
        let z = self[0] * other[1] - self[1] * other[0];
        Self::new(x, y, z)
    }
    /// Create a new vector that is normalized
    pub fn get_normalized(&self) -> Self {
        let mut cloned = self.clone();
        cloned.normalize();
        cloned
    }
}
impl core::ops::Index<usize> for Vector {
    type Output = f32;
    fn index(&self, index: usize) -> &Self::Output {
        &self.0[index]
    }
}
impl core::ops::IndexMut<usize> for Vector {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.0[index]
    }
}
impl From<[f32; 3]> for Vector {
    fn from(value: [f32; 3]) -> Self {
        Self(value)
    }
}

/// A 3x3 Matrix
#[derive(Debug, Clone)]
pub struct Matrix([Vector; 3]);
impl Matrix {
    /// Create a new identity matrix
    ///
    /// ```text
    /// |-----|-----|-----|
    /// | 1.0 | 0.0 | 0.0 |
    /// | 0.0 | 1.0 | 0.0 |
    /// | 0.0 | 0.0 | 1.0 |
    /// |-----|-----|-----|
    /// ```
    pub fn identity() -> Self {
        let vec0 = Vector::new(1.0, 0.0, 0.0);
        let vec1 = Vector::new(0.0, 1.0, 0.0);
        let vec2 = Vector::new(0.0, 0.0, 1.0);
        Self([vec0, vec1, vec2])
    }
    /// Multiply this matrix by a [`Vector`]. Produces a new [`Vector`]
    pub fn mul(&self, v: &Vector) -> Vector {
        let x = self[0][0] * v[0] + self[0][1] * v[1] + self[0][2] * v[2];
        let y = self[1][0] * v[0] + self[1][1] * v[1] + self[1][2] * v[2];
        let z = self[2][0] * v[0] + self[2][1] * v[1] + self[2][2] * v[2];
        Vector::new(x, y, z)
    }
    /// Add the `(tx, ty)` values to the translation portion of the matrix.
    /// ```text
    /// |-----|-----|----------|
    /// | m00 | m01 | tx + m02 |
    /// | m10 | m11 | ty + m12 |
    /// | m20 | m21 |   m22    |
    /// |-----|-----|----------|
    /// ```
    pub fn translate(&mut self, tx: f32, ty: f32) {
        self[0][2] += tx;
        self[1][2] += ty;
    }

    /// Scale the `(sx, sy)` values to the scaling portion of the matrix
    /// ```text
    /// |----------|----------|-----|
    /// | m00 * sx |   m01    | tx  |
    /// |   m10    | m11 * sy | ty  |
    /// |   m20    |   m21    | m22 |
    /// |----------|----------|-----|
    /// ```
    pub fn scale(&mut self, sx: f32, sy: f32) {
        self[0][0] *= sx;
        self[1][1] *= sy;
    }
}
impl Default for Matrix {
    fn default() -> Self {
        Self::identity()
    }
}
impl From<[Vector; 3]> for Matrix {
    fn from(value: [Vector; 3]) -> Self {
        Self(value)
    }
}
impl core::ops::Index<usize> for Matrix {
    type Output = Vector;
    fn index(&self, index: usize) -> &Self::Output {
        &self.0[index]
    }
}
impl core::ops::IndexMut<usize> for Matrix {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.0[index]
    }
}

/// # Get the framebuffer dimensions from the frame buffer control device
/// ## Arguments
/// * `fbcon` - an open (for writing) [`FileDescriptor`] of the frame buffer control device
/// ## Returns
/// * [`Result::Ok`] - (width, height) in a tuple as (usize, usize).
/// * [`Result::Err`] - [`crate::error::Error`]
pub fn get_fb_dimensions(fbcon: &mut FileDescriptor) -> Result<(usize, usize), Error> {
    use crate::fs::Read;
    let mut buffer = [0_u8; 8];
    fbcon.read_exact(&mut buffer)?;
    let w = u32::from_le_bytes([buffer[0], buffer[1], buffer[2], buffer[3]]);
    let h = u32::from_le_bytes([buffer[4], buffer[5], buffer[6], buffer[7]]);
    Ok((w as usize, h as usize))
}
