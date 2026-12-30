//! eDonkey2000 / eMule wire constants.
//!
//! Source: `Source/Kernel/eDonkey/Protocol.cs` (Lphant 1.01, GPLv2).

pub use lphant_core::ed2k::{CRUMB_SIZE, PART_SIZE};

/// eDonkey block size used by the transfer protocol.
pub const BLOCK_SIZE: u64 = 184_320;

pub const EDONKEY_VERSION: u8 = 0x3C;
pub const EMULE_PROTOCOL_VERSION: u8 = 0x01;
pub const EMULE_VERSION: u8 = 0x30;

pub const MAX_REQUESTS_PER_SERVER: u8 = 35;
pub const MAX_SEARCH_RESULTS: u32 = 300;

/// First byte of every eDonkey TCP packet.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Header {
    EDonkey = 0xE3,
}

/// Protocol marker used by eDonkey/eMule/mlDonkey.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtocolType {
    EDonkey = 0xE3,
    Packet = 0xD4,
    EMule = 0xC5,
    MlDonkey = 0x00,
}

impl ProtocolType {
    pub fn from_u8(value: u8) -> Option<Self> {
        Some(match value {
            0xE3 => Self::EDonkey,
            0xD4 => Self::Packet,
            0xC5 => Self::EMule,
            0x00 => Self::MlDonkey,
            _ => return None,
        })
    }
}

/// Server commands (TCP).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerCommand {
    LoginRequest = 0x01,
    GetServerList = 0x14,
    OfferFiles = 0x15,
    SearchRequest = 0x16,
    GetSources = 0x19,
    CallBackRequest = 0x1C,
    QueryMoreResults = 0x21,
    GetSourcesObfu = 0x23,
    ServerList = 0x32,
    SearchResult = 0x33,
    ServerState = 0x34,
    CallBackRequested = 0x35,
    ServerMessage = 0x38,
    IDChange = 0x40,
    ServerIdent = 0x41,
    FoundSources = 0x42,
    FoundSourcesObfu = 0x44,
}

impl ServerCommand {
    pub fn from_u8(value: u8) -> Option<Self> {
        Some(match value {
            0x01 => Self::LoginRequest,
            0x14 => Self::GetServerList,
            0x15 => Self::OfferFiles,
            0x16 => Self::SearchRequest,
            0x19 => Self::GetSources,
            0x1C => Self::CallBackRequest,
            0x21 => Self::QueryMoreResults,
            0x23 => Self::GetSourcesObfu,
            0x32 => Self::ServerList,
            0x33 => Self::SearchResult,
            0x34 => Self::ServerState,
            0x35 => Self::CallBackRequested,
            0x38 => Self::ServerMessage,
            0x40 => Self::IDChange,
            0x41 => Self::ServerIdent,
            0x42 => Self::FoundSources,
            0x44 => Self::FoundSourcesObfu,
            _ => return None,
        })
    }
}

/// Client commands (TCP).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientCommand {
    Hello = 0x01,
    SendingPart = 0x46,
    RequestParts = 0x47,
    FileRequestAnswerNoFile = 0x48,
    EndOfDownload = 0x49,
    AskSharedFiles = 0x4A,
    AskSharedFilesAnswer = 0x4B,
    HelloAnswer = 0x4C,
    ChangeClientID = 0x4D,
    Message = 0x4E,
    SetRequestFileID = 0x4F,
    FileState = 0x50,
    HashSetRequest = 0x51,
    HashSetAnswer = 0x52,
    StartUploadRequest = 0x54,
    AcceptUploadRequest = 0x55,
    CancelTransfer = 0x56,
    OutOfPartRequest = 0x57,
    FileRequest = 0x58,
    FileRequestAnswer = 0x59,
    ChangeSlot = 0x5B,
    QueueRank = 0x5C,
    HordeSlotRequest = 0x65,
    CrumbSetResponse = 0x68,
    CrumbSetRequest = 0x69,
}

impl ClientCommand {
    pub fn from_u8(value: u8) -> Option<Self> {
        Some(match value {
            0x01 => Self::Hello,
            0x46 => Self::SendingPart,
            0x47 => Self::RequestParts,
            0x48 => Self::FileRequestAnswerNoFile,
            0x49 => Self::EndOfDownload,
            0x4A => Self::AskSharedFiles,
            0x4B => Self::AskSharedFilesAnswer,
            0x4C => Self::HelloAnswer,
            0x4D => Self::ChangeClientID,
            0x4E => Self::Message,
            0x4F => Self::SetRequestFileID,
            0x50 => Self::FileState,
            0x51 => Self::HashSetRequest,
            0x52 => Self::HashSetAnswer,
            0x54 => Self::StartUploadRequest,
            0x55 => Self::AcceptUploadRequest,
            0x56 => Self::CancelTransfer,
            0x57 => Self::OutOfPartRequest,
            0x58 => Self::FileRequest,
            0x59 => Self::FileRequestAnswer,
            0x5B => Self::ChangeSlot,
            0x5C => Self::QueueRank,
            0x65 => Self::HordeSlotRequest,
            0x68 => Self::CrumbSetResponse,
            0x69 => Self::CrumbSetRequest,
            _ => return None,
        })
    }
}

/// Extended (eMule) client commands (TCP).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientCommandExt {
    EMuleInfo = 0x01,
    EMuleInfoAnswer = 0x02,
    CompressedPart = 0x40,
    QueueRanking = 0x60,
    FileDescription = 0x61,
    SourcesRequest = 0x81,
    SourcesResult = 0x82,
    CompressedPartI64 = 0xA1,
    SendingPartI64 = 0xA2,
    RequestPartsI64 = 0xA3,
}

impl ClientCommandExt {
    pub fn from_u8(value: u8) -> Option<Self> {
        Some(match value {
            0x01 => Self::EMuleInfo,
            0x02 => Self::EMuleInfoAnswer,
            0x40 => Self::CompressedPart,
            0x60 => Self::QueueRanking,
            0x61 => Self::FileDescription,
            0x81 => Self::SourcesRequest,
            0x82 => Self::SourcesResult,
            0xA1 => Self::CompressedPartI64,
            0xA2 => Self::SendingPartI64,
            0xA3 => Self::RequestPartsI64,
            _ => return None,
        })
    }
}

/// Extended (eMule) client commands (UDP).
///
/// Source: `Protocol.ClientCommandExtUDP` of Lphant 1.01. These ride on
/// top of the `EMule` protocol marker (`0xC5`) without the TCP packet
/// header.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientCommandExtUdp {
    ReaskFilePing = 0x90,
    ReaskAck = 0x91,
    FileNotFound = 0x92,
    QueueFull = 0x93,
}

impl ClientCommandExtUdp {
    pub fn from_u8(value: u8) -> Option<Self> {
        Some(match value {
            0x90 => Self::ReaskFilePing,
            0x91 => Self::ReaskAck,
            0x92 => Self::FileNotFound,
            0x93 => Self::QueueFull,
            _ => return None,
        })
    }
}

/// Tags inside a `.part.met` file.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileTag {
    Name = 0x01,
    Size = 0x02,
    Type = 0x03,
    Format = 0x04,
    LastSeenComplete = 0x05,
    Transfered = 0x08,
    GapStart = 0x09,
    GapEnd = 0x0A,
    Description = 0x0B,
    PartFileName = 0x12,
    Priority = 0x13,
    State = 0x14,
    Sources = 0x15,
    Permissions = 0x16,
    UploadPriority = 0x17,
    Completed = 0x30,
    FileSizeHi = 0x3A,
    FileRating = 0xF7,
    Comment = 0x50,
    Rating = 0x51,
    Category = 0x53,
    CorruptedPart = 0x70,
}

impl FileTag {
    pub fn from_u8(value: u8) -> Option<Self> {
        Some(match value {
            0x01 => Self::Name,
            0x02 => Self::Size,
            0x03 => Self::Type,
            0x04 => Self::Format,
            0x05 => Self::LastSeenComplete,
            0x08 => Self::Transfered,
            0x09 => Self::GapStart,
            0x0A => Self::GapEnd,
            0x0B => Self::Description,
            0x12 => Self::PartFileName,
            0x13 => Self::Priority,
            0x14 => Self::State,
            0x15 => Self::Sources,
            0x16 => Self::Permissions,
            0x17 => Self::UploadPriority,
            0x30 => Self::Completed,
            0x3A => Self::FileSizeHi,
            0xF7 => Self::FileRating,
            0x50 => Self::Comment,
            0x51 => Self::Rating,
            0x53 => Self::Category,
            0x70 => Self::CorruptedPart,
            _ => return None,
        })
    }
}

/// Magic at the start of a `.part.met` file.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartMet {
    EMule = 0xE0,
    EDonkeyNew = 0xE1,
    EMuleLarge = 0xE2,
    EDonkeyOld = 0x02,
}

impl PartMet {
    pub fn from_u8(value: u8) -> Option<Self> {
        Some(match value {
            0xE0 => Self::EMule,
            0xE1 => Self::EDonkeyNew,
            0xE2 => Self::EMuleLarge,
            0x02 => Self::EDonkeyOld,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_commands() {
        for value in 0u8..=255 {
            if let Some(cmd) = ServerCommand::from_u8(value) {
                assert_eq!(cmd as u8, value);
            }
            if let Some(cmd) = ClientCommand::from_u8(value) {
                assert_eq!(cmd as u8, value);
            }
        }
        assert_eq!(ServerCommand::LoginRequest as u8, 0x01);
        assert_eq!(ClientCommand::SendingPart as u8, 0x46);
        assert_eq!(FileTag::CorruptedPart as u8, 0x70);
        assert_eq!(PartMet::EDonkeyNew as u8, 0xE1);
        for value in 0u8..=255 {
            if let Some(cmd) = ClientCommandExtUdp::from_u8(value) {
                assert_eq!(cmd as u8, value);
            }
        }
        assert_eq!(ClientCommandExtUdp::ReaskFilePing as u8, 0x90);
        assert_eq!(ClientCommandExtUdp::ReaskAck as u8, 0x91);
        assert_eq!(ClientCommandExtUdp::FileNotFound as u8, 0x92);
        assert_eq!(ClientCommandExtUdp::QueueFull as u8, 0x93);
    }

    #[test]
    fn constants_match_lphant_101() {
        assert_eq!(PART_SIZE, 9_728_000);
        assert_eq!(CRUMB_SIZE, 486_400);
        assert_eq!(BLOCK_SIZE, 184_320);
        assert_eq!(EDONKEY_VERSION, 0x3C);
    }
}
