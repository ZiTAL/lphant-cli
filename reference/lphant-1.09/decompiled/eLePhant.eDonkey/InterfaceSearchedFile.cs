using System;
using eLePhant.Types;

namespace eLePhant.eDonkey;

[Serializable]
public class InterfaceSearchedFile
{
	public string Name;

	public string strFileHash;

	public uint Size;

	public uint Avaibility;

	public string Codec;

	public uint BitRate;

	public string Length;

	public Constants.SearchResultState ResultState;

	public bool Completed;

	public uint Complete;
}
