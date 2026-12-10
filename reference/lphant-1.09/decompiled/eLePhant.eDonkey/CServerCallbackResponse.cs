using System.IO;

namespace eLePhant.eDonkey;

internal class CServerCallbackResponse
{
	public uint IP;

	public ushort Port;

	public CServerCallbackResponse(MemoryStream buffer)
	{
		if (buffer.Length == 6)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			IP = binaryReader.ReadUInt32();
			Port = binaryReader.ReadUInt16();
			binaryReader.Close();
			buffer.Close();
			binaryReader = null;
			buffer = null;
		}
	}
}
