using System.IO;
using System.Text;

namespace eLePhant.eDonkey;

internal class CServerResponseStatusUDP
{
	public string name;

	public string description;

	public CServerResponseStatusUDP(MemoryStream buffer)
	{
		BinaryReader binaryReader = new BinaryReader(buffer);
		ushort count = binaryReader.ReadUInt16();
		byte[] bytes = binaryReader.ReadBytes(count);
		name = Encoding.Default.GetString(bytes);
		count = binaryReader.ReadUInt16();
		bytes = binaryReader.ReadBytes(count);
		description = Encoding.Default.GetString(bytes);
		binaryReader.Close();
		buffer.Close();
		binaryReader = null;
		buffer = null;
	}
}
