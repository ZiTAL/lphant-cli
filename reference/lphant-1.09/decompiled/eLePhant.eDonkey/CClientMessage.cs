using System.IO;
using System.Text;

namespace eLePhant.eDonkey;

internal class CClientMessage
{
	public string Message;

	public CClientMessage(MemoryStream buffer)
	{
		BinaryReader binaryReader = new BinaryReader(buffer);
		ushort num = binaryReader.ReadUInt16();
		if (num > 128)
		{
			num = 128;
		}
		if (num == 0)
		{
			Message = "";
		}
		else
		{
			byte[] bytes = binaryReader.ReadBytes(num);
			UTF8Encoding uTF8Encoding = new UTF8Encoding(encoderShouldEmitUTF8Identifier: false, throwOnInvalidBytes: true);
			try
			{
				Message = uTF8Encoding.GetString(bytes);
			}
			catch
			{
				Message = Encoding.Default.GetString(bytes);
			}
		}
		binaryReader.Close();
		buffer.Close();
		binaryReader = null;
		buffer = null;
	}

	public CClientMessage(MemoryStream buffer, string message)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(78, binaryWriter, Protocol.ProtocolType.eDonkey);
		if (message.Length > 128)
		{
			Message = message.Substring(0, 128);
		}
		byte[] bytes = Encoding.UTF8.GetBytes(message);
		binaryWriter.Write((ushort)bytes.Length);
		binaryWriter.Write(bytes);
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
	}
}
