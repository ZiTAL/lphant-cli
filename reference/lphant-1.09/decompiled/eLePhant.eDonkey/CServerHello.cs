using System.IO;

namespace eLePhant.eDonkey;

internal class CServerHello
{
	public CServerHello(MemoryStream buffer)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(1, binaryWriter);
		binaryWriter.Write(CKernel.Preferences.GetByteArray("UserHash"));
		binaryWriter.Write(CKernel.Preferences.GetUInt("ID"));
		binaryWriter.Write(CKernel.Preferences.GetUShort("TCPPort"));
		uint value = 5u;
		binaryWriter.Write(value);
		new ParameterWriter(1, CKernel.Preferences.GetString("UserName"), binaryWriter);
		new ParameterWriter(17, 60u, binaryWriter);
		new ParameterWriter(15, CKernel.Preferences.GetUShort("TCPPort"), binaryWriter);
		new ParameterWriter(32, 5u, binaryWriter);
		new ParameterWriter(251, 335815680u, binaryWriter);
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
	}
}
