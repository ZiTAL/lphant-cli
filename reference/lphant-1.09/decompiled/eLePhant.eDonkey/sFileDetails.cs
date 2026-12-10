using System;
using System.Collections;

namespace eLePhant.eDonkey;

[Serializable]
public struct sFileDetails
{
	public string FileName;

	public string DiskFileName;

	public byte Type;

	public Hashtable ListDetails;
}
