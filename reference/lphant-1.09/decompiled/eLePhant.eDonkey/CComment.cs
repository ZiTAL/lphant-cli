using System.IO;
using System.Text;

namespace eLePhant.eDonkey;

internal class CComment
{
	public byte rating;

	public string comment;

	public CComment(MemoryStream buffer)
	{
		BinaryReader binaryReader = new BinaryReader(buffer);
		rating = binaryReader.ReadByte();
		int num = binaryReader.ReadInt32();
		if (num > 150)
		{
			num = 150;
		}
		if (num == 0)
		{
			comment = "";
		}
		else
		{
			byte[] bytes = binaryReader.ReadBytes(num);
			comment = Encoding.UTF8.GetString(bytes);
		}
		binaryReader.Close();
		buffer.Close();
		binaryReader = null;
		buffer = null;
	}

	public CComment(MemoryStream buffer, byte rating, string comment)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(97, binaryWriter, Protocol.ProtocolType.eMule);
		binaryWriter.Write(rating);
		if (comment != null && comment.Length > 0)
		{
			if (comment.Length > 150)
			{
				comment = comment.Substring(0, 150);
			}
			byte[] bytes = Encoding.UTF8.GetBytes(comment);
			binaryWriter.Write((uint)bytes.Length);
			binaryWriter.Write(bytes);
		}
		else
		{
			binaryWriter.Write(0u);
		}
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
	}
}
