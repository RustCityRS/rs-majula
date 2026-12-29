use crate::network::game::client::ClientProtMessage;
use crate::network::game::client_prot_category::ClientProtCategory;
use crate::network::game::client_prot_frame::ClientProtFrame;
use crate::network::game::client_prot_message::ClientProtMessageInfo;
#[cfg(since_592)]
use crate::network::game::client_prot_message::string_end;
use rs_io::Packet;
use rs_protocol_macros::client_prot;
#[cfg(since_592)]
use rs_ver::STRING_TERMINATOR;

#[cfg(rev = "530")]
#[client_prot(Fixed(9), UserEvent)]
pub struct FriendSetRank {
    pub rank: i8,
    pub user37: i64,
}

#[cfg(rev = "530")]
impl ClientProtMessage for FriendSetRank {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        let rank = buf.g1_alt1() as i8;
        let user37 = buf.g8s();
        FriendSetRank { rank, user37 }
    }
}

#[cfg(since_592)]
#[client_prot(VarByte { min: 2 }, UserEvent)]
pub struct FriendSetRank {
    pub rank: i8,
    pub name: String,
}

#[cfg(since_592)]
impl ClientProtMessage for FriendSetRank {
    #[cfg(before_742)]
    fn validate(data: &[u8]) -> bool {
        string_end(data, 1) == Some(data.len())
    }

    #[cfg(rev = "742")]
    fn validate(data: &[u8]) -> bool {
        string_end(data, 0).is_some_and(|end| end + 1 == data.len())
    }

    fn decode(buf: &mut Packet, _: usize) -> Self {
        #[cfg(rev = "592")]
        let rank = buf.g1_alt3() as i8;
        #[cfg(rev = "647")]
        let rank = buf.g1_alt1() as i8;
        let name = buf.gjstr(STRING_TERMINATOR);
        #[cfg(rev = "742")]
        let rank = buf.g1_alt1() as i8;
        FriendSetRank { rank, name }
    }
}
