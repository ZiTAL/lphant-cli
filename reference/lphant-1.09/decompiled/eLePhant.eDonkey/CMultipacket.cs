using System.IO;
using System.Text;

namespace eLePhant.eDonkey;

internal class CMultipacket
{
	public byte[] Hash;

	public byte[] Parts;

	public bool FileRequestIDAsked;

	public bool FileRequestAsked;

	public bool SourceRequestAsked;

	public string WebCacheName;

	public byte[] MasterKey;

	public CMultipacket(byte[] Hash, byte[] Parts, bool allowSourceExchange, MemoryStream buffer, string webCacheName, byte[] remoteMasterKey)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(146, binaryWriter, Protocol.ProtocolType.eMule);
		binaryWriter.Write(Hash, 0, 16);
		binaryWriter.Write((byte)88);
		CFileRequest.WriteFileStatus(Parts, binaryWriter);
		binaryWriter.Write((byte)79);
		if (allowSourceExchange)
		{
			binaryWriter.Write((byte)129);
		}
		if (webCacheName.Length > 0)
		{
			binaryWriter.Write((byte)103);
			byte[] bytes = Encoding.Default.GetBytes(webCacheName);
			binaryWriter.Write((ushort)bytes.Length);
			binaryWriter.Write(bytes);
			binaryWriter.Write((byte)104);
			binaryWriter.Write(remoteMasterKey);
		}
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
	}

	public CMultipacket(MemoryStream buffer)
	{
		FileRequestIDAsked = false;
		SourceRequestAsked = false;
		FileRequestAsked = false;
		WebCacheName = null;
		MasterKey = null;
		BinaryReader binaryReader = new BinaryReader(buffer);
		Hash = binaryReader.ReadBytes(16);
		while (binaryReader.PeekChar() >= 0)
		{
			switch (binaryReader.ReadByte())
			{
			case 88:
				Parts = CFileRequest.ReadFileStatus(binaryReader);
				FileRequestAsked = true;
				break;
			case 79:
				FileRequestIDAsked = true;
				break;
			case 129:
				SourceRequestAsked = true;
				break;
			case 103:
			{
				ushort count = binaryReader.ReadUInt16();
				byte[] bytes = binaryReader.ReadBytes(count);
				WebCacheName = Encoding.Default.GetString(bytes);
				WebCacheName.Trim();
				WebCacheName.ToLower();
				break;
			}
			case 104:
				MasterKey = binaryReader.ReadBytes(16);
				break;
			}
		}
	}
}
