using System.IO;

namespace eLePhant.eDonkey;

internal class DonkeyHeader
{
	public Protocol.ProtocolType eDonkeyID;

	public uint Packetlength;

	public byte Command;

	public DonkeyHeader(byte command)
	{
		eDonkeyID = Protocol.ProtocolType.eDonkey;
		Command = command;
		Packetlength = 6u;
	}

	public DonkeyHeader(byte command, Protocol.ProtocolType protocol)
	{
		eDonkeyID = protocol;
		Command = command;
		Packetlength = 6u;
	}

	public DonkeyHeader(byte command, BinaryWriter writer)
	{
		eDonkeyID = Protocol.ProtocolType.eDonkey;
		Command = command;
		Packetlength = 6u;
		Serialize(writer);
	}

	public DonkeyHeader(byte command, BinaryWriter writer, Protocol.ProtocolType protocol)
	{
		eDonkeyID = protocol;
		Command = command;
		Packetlength = 6u;
		Serialize(writer);
	}

	public DonkeyHeader(MemoryStream buffer)
	{
		BinaryReader binaryReader = new BinaryReader(buffer);
		eDonkeyID = (Protocol.ProtocolType)binaryReader.ReadByte();
		Packetlength = (uint)binaryReader.ReadInt32();
		Command = binaryReader.ReadByte();
	}

	public void Serialize(BinaryWriter writer)
	{
		writer.Write((byte)eDonkeyID);
		writer.Write(Packetlength);
		writer.Write(Command);
	}
}
