#[cfg(since_530)]
use crate::network::game::client::ClientProtEncode;
use crate::network::game::client::ClientProtMessage;
#[cfg(since_530)]
use crate::network::game::client_prot::ClientProt;
use crate::network::game::client_prot_category::ClientProtCategory;
use crate::network::game::client_prot_frame::ClientProtFrame;
use crate::network::game::client_prot_message::{ClientProtMessageInfo, string_end};
use rs_io::Packet;
use rs_protocol_macros::client_prot;
use rs_ver::STRING_TERMINATOR;

#[client_prot(VarByte { min: 1 }, UserEvent)]
pub struct ResumePStringDialog {
    pub text: String,
}

impl ClientProtMessage for ResumePStringDialog {
    fn validate(data: &[u8]) -> bool {
        string_end(data, 0) == Some(data.len())
    }

    fn decode(buf: &mut Packet, _: usize) -> Self {
        ResumePStringDialog {
            text: buf.gjstr(STRING_TERMINATOR),
        }
    }
}

#[cfg(since_530)]
impl ClientProtEncode for ResumePStringDialog {
    const PROT: ClientProt = ClientProt::ResumePStringDialog;

    fn encode(&self, buf: &mut Packet) {
        buf.pjstr(&self.text, STRING_TERMINATOR);
    }
}
