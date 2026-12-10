using System.Collections;
using System.Runtime.Remoting;
using System.Runtime.Remoting.Channels;
using System.Runtime.Remoting.Channels.Tcp;

namespace eLePhant.eDonkey;

internal class CRemoting
{
	private TcpServerChannel m_lPhantChannel;

	private int puerto;

	private string[] IPPermitida;

	public string[] GetIPPermitida()
	{
		return IPPermitida;
	}

	public CRemoting()
	{
		//IL_00dc: Unknown result type (might be due to invalid IL or missing references)
		//IL_00e6: Expected O, but got Unknown
		puerto = CKernel.Preferences.GetInt("RemoteControlPort", 4670);
		IPPermitida = CKernel.Preferences.GetStringArray("AllowedIP");
		Hashtable hashtable = new Hashtable
		{
			{ "name", "eLePhantService" },
			{ "priority", "10" },
			{ "port", puerto },
			{ "supressChannelData", true },
			{ "useIpAddress", true },
			{ "rejectRemoteRequests", false }
		};
		Hashtable properties = new Hashtable
		{
			{ "includeVersions", true },
			{ "typeFilterLevel", "Full" }
		};
		Hashtable providerData = new Hashtable();
		eLePhantServerSinkProvider eLePhantServerSinkProvider2 = new eLePhantServerSinkProvider(properties, providerData);
		m_lPhantChannel = new TcpServerChannel((IDictionary)hashtable, (IServerChannelSinkProvider)(object)eLePhantServerSinkProvider2);
		ChannelServices.RegisterChannel((IChannel)(object)m_lPhantChannel);
		RemotingConfiguration.RegisterWellKnownServiceType(typeof(CInterfaceGateway), "InterfazRemota", (WellKnownObjectMode)1);
	}

	~CRemoting()
	{
		ChannelServices.UnregisterChannel((IChannel)(object)m_lPhantChannel);
		RemotingConfiguration.Configure((string)null);
	}
}
