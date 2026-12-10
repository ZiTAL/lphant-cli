using System.IO;
using System.Text;

namespace eLePhant.eDonkey;

internal class CParameterReader
{
	public byte type;

	public byte id;

	public string nombreParam;

	public string valorString;

	public uint valorNum;

	public CParameterReader(BinaryReader reader)
	{
		type = reader.ReadByte();
		ushort num = reader.ReadUInt16();
		if (num == 1)
		{
			id = reader.ReadByte();
		}
		else if (num > 0)
		{
			nombreParam = new string(reader.ReadChars(num));
		}
		if (type == 2)
		{
			num = reader.ReadUInt16();
			byte[] bytes = reader.ReadBytes(num);
			UTF8Encoding uTF8Encoding = new UTF8Encoding(encoderShouldEmitUTF8Identifier: false, throwOnInvalidBytes: true);
			try
			{
				valorString = uTF8Encoding.GetString(bytes);
				return;
			}
			catch
			{
				valorString = Encoding.Default.GetString(bytes);
				return;
			}
		}
		if (type == 3)
		{
			valorNum = reader.ReadUInt32();
		}
		else if (type == 4)
		{
			reader.ReadBytes(4);
		}
		else if (type == 1)
		{
			reader.ReadBytes(16);
		}
		else if (type == 5)
		{
			reader.ReadByte();
		}
	}
}
