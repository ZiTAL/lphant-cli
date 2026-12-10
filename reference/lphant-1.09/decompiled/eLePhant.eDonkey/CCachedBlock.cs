using System.Net;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CCachedBlock
{
	public CElement Element;

	public uint StartOffset;

	public uint EndOffset;

	public byte[] Key;

	public string HostPort;

	public uint RealStartOffset;

	public uint RealEndOffset;

	public uint ID;

	public uint IPClient;

	public ushort PortClient;

	public CCachedBlock(CCmdCachedBlock block, CClient client2)
	{
		Element = CKernel.FilesList[block.FileHash];
		StartOffset = block.StartOffset;
		EndOffset = block.EndOffset;
		RealStartOffset = StartOffset;
		RealEndOffset = EndOffset;
		ID = block.Id;
		if (Element == null || Element.File.Completed || Element.File.FileStatus != 0 || !Element.File.GetNewBlock(ref RealStartOffset, ref RealEndOffset))
		{
			Element = null;
			CLog.Log(Constants.Log.Verbose, "Cached block not needed");
			return;
		}
		Key = block.RemoteKey;
		string text = new IPAddress(block.IPClient).ToString();
		HostPort = text + ":" + block.PortClient;
		IPClient = block.IPClient;
		PortClient = block.PortClient;
	}
}
