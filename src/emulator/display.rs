const SCREEN_WIDTH: usize = 64;
const SCREEN_HEIGHT: usize = 32;

#[derive(Clone, Copy)]
pub struct Display {
    pub width: usize,
    pub height: usize,
    pub screen: [[bool; SCREEN_HEIGHT]; SCREEN_WIDTH],
}

impl Display {
    pub fn new() -> Self {
        return Self {
            width: SCREEN_WIDTH,
            height: SCREEN_HEIGHT,
            screen: [[false; SCREEN_HEIGHT]; SCREEN_WIDTH],
        };
    }

    pub fn cls(&mut self) {
        self.screen = [[false; SCREEN_HEIGHT]; SCREEN_WIDTH];
    }
}
