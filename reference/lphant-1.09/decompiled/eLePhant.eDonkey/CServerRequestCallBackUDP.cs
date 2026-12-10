using System.IO;

namespace eLePhant.eDonkey;

internal class CServerRequestCallBackUDP
{
	public CServerRequestCallBackUDP(uint ID, uint IP, ushort Port, MemoryStream buffer)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		binaryWriter.Write((byte)227);
		binaryWriter.Write((byte)156);
		binaryWriter.Write(IP);
		binaryWriter.Write(Port);
		binaryWriter.Write(ID);
	}
}
