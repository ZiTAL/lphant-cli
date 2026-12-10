using System.IO;

namespace eLePhant.eDonkey;

internal class CParametersSaver
{
	public CParametersSaver(byte type, byte id, string name, string valueString, uint valueNum, BinaryWriter writer)
	{
		switch (type)
		{
		case 2:
			if (name != null)
			{
				new ParameterWriter(name, valueString, writer);
			}
			else
			{
				new ParameterWriter(id, valueString, writer);
			}
			break;
		case 3:
			if (name != null)
			{
				new ParameterWriter(name, valueNum, writer);
			}
			else
			{
				new ParameterWriter(id, valueNum, writer);
			}
			break;
		}
	}
}
