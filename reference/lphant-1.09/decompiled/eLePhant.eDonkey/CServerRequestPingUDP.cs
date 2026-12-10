using System;
using System.IO;

namespace eLePhant.eDonkey;

internal class CServerRequestPingUDP
{
	public uint rndvalping;

	public CServerRequestPingUDP(MemoryStream buffer)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		binaryWriter.Write((byte)227);
		binaryWriter.Write((byte)150);
		Random random = new Random();
		rndvalping = (uint)(1437204480 + (ushort)random.Next());
		binaryWriter.Write(rndvalping);
	}
}
