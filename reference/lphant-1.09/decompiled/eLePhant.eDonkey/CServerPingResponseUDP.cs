using System.IO;

namespace eLePhant.eDonkey;

internal class CServerPingResponseUDP
{
	public uint rndretval;

	public uint nUsers;

	public uint nfiles;

	public uint nMaxUsers;

	public CServerPingResponseUDP(MemoryStream buffer)
	{
		BinaryReader binaryReader = new BinaryReader(buffer);
		rndretval = binaryReader.ReadUInt32();
		nUsers = binaryReader.ReadUInt32();
		nfiles = binaryReader.ReadUInt32();
		if (buffer.Length >= 16)
		{
			nMaxUsers = binaryReader.ReadUInt32();
		}
		binaryReader.Close();
		buffer.Close();
		binaryReader = null;
		buffer = null;
	}
}
