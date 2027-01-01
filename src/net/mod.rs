//! Playing with other computers. The game keeps its own way of playing on a local network, untouched: what is here only
//! carries its messages. Every computer has an address on a private network that exists between the players alone, and
//! messages go straight from one player to the other, over the house's network or over the Internet.
pub mod code;
pub mod link;
pub mod pack;
pub mod router;
pub mod sockets;
/// The port each player listens on, one of these: the first that is free.
pub const PORT: u16 = 53286;
pub const PORTS: u16 = 4;
/// The most players the game takes in a race.
pub const PLAYERS: usize = 6;
