using System;
using eLePhant.Types;

namespace eLePhant.eDonkey;

[Serializable]
public class InterfaceServer
{
	public string Name;

	public string IP;

	public uint ID;

	public ushort Port;

	public DateTime LastConnection;

	public byte FailedConnections;

	public uint Users;

	public uint Files;

	public Constants.ServerPriority Priority;

	public uint LastPingTime;
}
