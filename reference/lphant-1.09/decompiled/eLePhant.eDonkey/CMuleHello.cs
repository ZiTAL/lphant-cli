using System.IO;

namespace eLePhant.eDonkey;

internal class CMuleHello
{
	public byte VersioneMule;

	public byte VersionEmuleProtocol;

	public byte VersionCompression;

	public byte VersionSourceExchange;

	public byte VersionUDP;

	public byte VersionComments;

	public byte VersionExtendedRequests;

	public uint VersionLphant;

	public uint IDClientCompatible;

	public ushort PortUDP;

	public string ModVersion;

	public CMuleHello(MemoryStream buffer, bool isResponse)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = ((!isResponse) ? new DonkeyHeader(1, binaryWriter, Protocol.ProtocolType.eMule) : new DonkeyHeader(2, binaryWriter, Protocol.ProtocolType.eMule));
		binaryWriter.Write((byte)48);
		binaryWriter.Write((byte)1);
		uint value = 8u;
		binaryWriter.Write(value);
		new ParameterWriter(32, 1u, binaryWriter);
		new ParameterWriter(33, CKernel.Preferences.GetUShort("UDPPort"), binaryWriter);
		new ParameterWriter(34, 4u, binaryWriter);
		new ParameterWriter(35, 2u, binaryWriter);
		new ParameterWriter(36, 1u, binaryWriter);
		new ParameterWriter(37, 1u, binaryWriter);
		new ParameterWriter(38, 20u, binaryWriter);
		new ParameterWriter(153, 9u, binaryWriter);
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
	}

	public CMuleHello(MemoryStream buffer)
	{
		BinaryReader binaryReader = new BinaryReader(buffer);
		VersioneMule = binaryReader.ReadByte();
		if (VersioneMule == 43)
		{
			VersioneMule = 34;
		}
		VersionEmuleProtocol = binaryReader.ReadByte();
		if (VersionEmuleProtocol == 1)
		{
			if (VersioneMule < 37 && VersioneMule > 34)
			{
				VersionUDP = 1;
			}
			if (VersioneMule < 37 && VersioneMule > 33)
			{
				VersionSourceExchange = 1;
			}
			if (VersioneMule == 36)
			{
				VersionComments = 1;
			}
		}
		PortUDP = 0;
		VersionCompression = 0;
		VersionSourceExchange = 1;
		ModVersion = "";
		uint num = binaryReader.ReadUInt32();
		if (VersionEmuleProtocol != 1)
		{
			return;
		}
		for (int i = 0; i != num; i++)
		{
			CParameterReader cParameterReader = new CParameterReader(binaryReader);
			switch (cParameterReader.id)
			{
			case 32:
				VersionCompression = (byte)cParameterReader.valorNum;
				break;
			case 33:
				PortUDP = (ushort)cParameterReader.valorNum;
				break;
			case 34:
				VersionUDP = (byte)cParameterReader.valorNum;
				break;
			case 35:
				VersionSourceExchange = (byte)cParameterReader.valorNum;
				break;
			case 36:
				VersionComments = (byte)cParameterReader.valorNum;
				break;
			case 37:
				VersionExtendedRequests = (byte)cParameterReader.valorNum;
				break;
			case 38:
				IDClientCompatible = cParameterReader.valorNum;
				break;
			case 85:
				ModVersion = cParameterReader.valorString;
				break;
			case 153:
				VersionLphant = cParameterReader.valorNum & 0xFFFFFFu;
				break;
			}
		}
		if (VersionCompression == 0)
		{
			VersionSourceExchange = 0;
			VersionExtendedRequests = 0;
			VersionComments = 0;
			PortUDP = 0;
		}
		binaryReader.Close();
		buffer.Close();
		binaryReader = null;
		buffer = null;
	}
}
