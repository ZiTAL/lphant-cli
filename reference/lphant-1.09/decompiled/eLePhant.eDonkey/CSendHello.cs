using System.IO;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CSendHello
{
	public CSendHello(bool response, MemoryStream buffer, CServer server, bool wcInfoNeeded)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader;
		if (response)
		{
			donkeyHeader = new DonkeyHeader(76, binaryWriter);
		}
		else
		{
			donkeyHeader = new DonkeyHeader(1, binaryWriter);
			binaryWriter.Write((byte)CKernel.Preferences.GetByteArray("UserHash").Length);
		}
		binaryWriter.Write(CKernel.Preferences.GetByteArray("UserHash"));
		binaryWriter.Write(CKernel.Preferences.GetUInt("ID"));
		binaryWriter.Write(CKernel.Preferences.GetUShort("TCPPort"));
		uint num = 5u;
		num += 2;
		binaryWriter.Write(num);
		string text = CKernel.Preferences.GetString("UserName");
		if (text.IndexOf("lphant") < 0)
		{
			text += " (Lphant.com)";
		}
		new ParameterWriter(1, text, binaryWriter);
		new ParameterWriter(17, 60u, binaryWriter);
		new ParameterWriter(251, 335815680u, binaryWriter);
		new ParameterWriter(249, CKernel.Preferences.GetUShort("UDPPort"), binaryWriter);
		new ParameterWriter(250, 0x14102110u | ((((Constants.AllowViewShared)CKernel.Preferences.GetEnum("AllowViewShared", Constants.AllowViewShared.Nobody) == Constants.AllowViewShared.Nobody) ? 1u : 0u) << 2) | 2u, binaryWriter);
		new ParameterWriter(105, 1095910196u, binaryWriter);
		uint num2 = 2u;
		if (wcInfoNeeded)
		{
			num2++;
		}
		new ParameterWriter(106, num2, binaryWriter);
		if (server == null)
		{
			binaryWriter.Write(0u);
			binaryWriter.Write((ushort)0);
		}
		else
		{
			binaryWriter.Write(server.IP);
			binaryWriter.Write(server.MainPort);
		}
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
	}
}
