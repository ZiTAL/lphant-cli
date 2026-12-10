using System.IO;
using System.Text;

namespace eLePhant.eDonkey;

internal class CServerDescription
{
	public string Name;

	public string Description;

	public CServerDescription(MemoryStream buffer)
	{
		BinaryReader binaryReader = new BinaryReader(buffer);
		binaryReader.ReadBytes(30);
		short count = binaryReader.ReadInt16();
		Name = Encoding.ASCII.GetString(binaryReader.ReadBytes(count));
		binaryReader.ReadBytes(4);
		count = binaryReader.ReadInt16();
		Description = Encoding.ASCII.GetString(binaryReader.ReadBytes(count));
		binaryReader.Close();
		buffer.Close();
		binaryReader = null;
		buffer = null;
	}
}
