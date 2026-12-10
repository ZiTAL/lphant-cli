using System.IO;

namespace eLePhant.eDonkey;

internal class CServerStatus
{
	public uint Users;

	public uint Files;

	public CServerStatus(MemoryStream buffer)
	{
		BinaryReader binaryReader = new BinaryReader(buffer);
		Users = binaryReader.ReadUInt32();
		Files = binaryReader.ReadUInt32();
		binaryReader.Close();
		buffer.Close();
		binaryReader = null;
		buffer = null;
	}
}
