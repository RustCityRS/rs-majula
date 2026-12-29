#[cfg(since_530)]
use crate::network::game::client::ClientProtEncode;
use crate::network::game::client::ClientProtMessage;
#[cfg(since_530)]
use crate::network::game::client_prot::ClientProt;
use crate::network::game::client_prot_category::ClientProtCategory;
use crate::network::game::client_prot_frame::ClientProtFrame;
use crate::network::game::client_prot_message::ClientProtMessageInfo;
#[cfg(since_530)]
use crate::network::game::client_prot_message::smart_end;
use rs_io::Packet;
use rs_protocol_macros::client_prot;

#[cfg_attr(before_530, client_prot(VarByte { min: 2 }, UserEvent))]
#[cfg_attr(any(rev = "530", since_647), client_prot(VarByte { min: 3 }, UserEvent))]
#[cfg_attr(rev = "592", client_prot(VarByte { min: 4 }, UserEvent))]
#[derive(Debug)]
pub struct MessagePublic {
    #[cfg(rev = "592")]
    pub mode: u8,
    pub colour: u8,
    pub effect: u8,
    #[cfg(since_530)]
    pub chars: u16,
    pub bytes: Vec<u8>,
}

#[cfg(before_530)]
impl ClientProtMessage for MessagePublic {
    fn decode(buf: &mut Packet, len: usize) -> Self {
        let colour = buf.g1();
        let effect = buf.g1();
        let mut bytes = vec![0; len - buf.pos];
        buf.gdata(&mut bytes, 0, len - buf.pos);
        MessagePublic {
            colour,
            effect,
            bytes,
        }
    }
}

#[cfg(since_530)]
impl ClientProtMessage for MessagePublic {
    fn validate(data: &[u8]) -> bool {
        smart_end(data, if cfg!(rev = "592") { 3 } else { 2 }).is_some()
    }

    fn decode(buf: &mut Packet, len: usize) -> Self {
        #[cfg(rev = "592")]
        let mode = buf.g1();
        let colour = buf.g1();
        let effect = buf.g1();
        let chars = buf.gsmart1or2() as u16;
        let bytes = buf.data[buf.pos..len].to_vec();
        buf.pos = len;
        MessagePublic {
            #[cfg(rev = "592")]
            mode,
            colour,
            effect,
            chars,
            bytes,
        }
    }
}

#[cfg(since_530)]
impl ClientProtEncode for MessagePublic {
    const PROT: ClientProt = ClientProt::MessagePublic;

    fn encode(&self, buf: &mut Packet) {
        #[cfg(rev = "592")]
        buf.p1(self.mode);
        buf.p1(self.colour);
        buf.p1(self.effect);
        buf.psmart1or2(self.chars as i32);
        buf.pdata(&self.bytes, 0, self.bytes.len());
    }
}
