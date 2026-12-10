using System;

namespace eLePhant.eDonkey;

[Serializable]
public struct SFriend
{
	public string Name;

	public uint ID;

	public ushort Port;

	public uint ServerIP;

	public ushort ServerPort;

	public string Software;

	public uint Version;

	public DateTime LastOnline;

	public byte[] UserHash;

	public string OurName;

	public bool FriendSlot;
}
