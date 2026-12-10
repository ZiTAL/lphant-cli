using System;
using System.Collections;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CKnownFileAttributes
{
	public string FileName;

	public DateTime Date;

	public uint Size;

	public Constants.Priority Priority;

	public byte Permisions;

	public ArrayList HashSet;

	public byte[] FileHash;

	public string Comment;

	public byte Rating;
}
