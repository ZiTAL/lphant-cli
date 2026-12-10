using System.IO;

namespace eLePhant.eDonkey;

internal class CServerProcessSources
{
	public CServerProcessSources(MemoryStream buffer, uint ServerIP, ushort ServerPort)
	{
		bool flag = true;
		BinaryReader binaryReader = new BinaryReader(buffer);
		do
		{
			byte[] fileHash = binaryReader.ReadBytes(16);
			byte b = binaryReader.ReadByte();
			while (b > 0)
			{
				uint iP = binaryReader.ReadUInt32();
				ushort port = binaryReader.ReadUInt16();
				b--;
				CKernel.ClientsList.AddClientToFile(iP, port, ServerIP, ServerPort, fileHash);
			}
			if (binaryReader.PeekChar() != 0 && binaryReader.PeekChar() != -1)
			{
				if (binaryReader.ReadByte() != 227)
				{
					flag = false;
				}
				if (binaryReader.PeekChar() == -1 || binaryReader.ReadByte() != 155)
				{
					flag = false;
				}
			}
			else
			{
				flag = false;
			}
		}
		while (flag);
		binaryReader.Close();
		buffer.Close();
		binaryReader = null;
		buffer = null;
	}
}
