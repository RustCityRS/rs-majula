use crate::network::game::server::ServerProtMessage;
use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::ServerProtMessageInfo;
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;

/// One Grand Exchange offer slot (0-5), as the rev-647 client keeps it in
/// `StockMarketOffer`.
///
/// The client's UPDATE_STOCKMARKET_SLOT (id 33, fixed 20 bytes) reads `g1 slot`,
/// then peeks `g1 state`: 0 empties the slot; anything else rewinds one byte
/// and reads `g1b state`, `g2 obj`, `g4 price`, `g4 count`,
/// `g4 completed count`, `g4 completed gold`. The state's low three bits are
/// the status the clientscripts test (`stockmarket_isofferempty` 0,
/// `stockmarket_isofferadding` 1, op 3911 2, `stockmarket_isofferfinished`
/// 5) and bit 8 marks a sell offer (`stockmarket_getoffertype` 1). The packet
/// is fixed size, so an empty slot is still 20 bytes.
#[server_prot(UpdateStockmarketSlot, Buffered, Fixed)]
pub struct UpdateStockmarketSlot {
    pub slot: u8,
    /// `status | 8` for a sell offer; 0 for an empty slot.
    pub state: u8,
    pub obj: u16,
    pub price: i32,
    pub count: i32,
    pub completed_count: i32,
    pub completed_gold: i32,
}

impl ServerProtMessage for UpdateStockmarketSlot {
    fn encode(&self, buf: &mut Packet) {
        buf.p1(self.slot);
        buf.p1(self.state);
        buf.p2(self.obj);
        buf.p4(self.price);
        buf.p4(self.count);
        buf.p4(self.completed_count);
        buf.p4(self.completed_gold);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.slot)
            + size_of_val(&self.state)
            + size_of_val(&self.obj)
            + size_of_val(&self.price)
            + size_of_val(&self.count)
            + size_of_val(&self.completed_count)
            + size_of_val(&self.completed_gold)
    }
}
