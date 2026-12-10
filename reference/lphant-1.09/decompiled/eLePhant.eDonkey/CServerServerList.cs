using System.IO;

namespace eLePhant.eDonkey;

internal class CServerServerList
{
	public byte NewServers;

	public CServerServerList(MemoryStream buffer)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(20, binaryWriter);
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
	}

	public CServerServerList(MemoryStream buffer, CServersList ServerList)
	{
		BinaryReader binaryReader = new BinaryReader(buffer);
		byte b = binaryReader.ReadByte();
		NewServers = 0;
		try
		{
			for (int i = 0; i != b; i++)
			{
				uint ip = binaryReader.ReadUInt32();
				ushort port = binaryReader.ReadUInt16();
				if (ServerList.Add(ip, port) != null)
				{
					NewServers++;
				}
			}
		}
		catch
		{
		}
		binaryReader.Close();
		buffer.Close();
		binaryReader = null;
		buffer = null;
	}
}
