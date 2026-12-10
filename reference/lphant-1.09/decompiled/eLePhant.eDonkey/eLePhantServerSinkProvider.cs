using System;
using System.Collections;
using System.Runtime.Remoting.Channels;
using System.Runtime.Serialization.Formatters;

namespace eLePhant.eDonkey;

[Serializable]
internal class eLePhantServerSinkProvider : IServerChannelSinkProvider
{
	private IServerChannelSinkProvider m_nextIServerChannelSink = null;

	private Hashtable m_Properties = new Hashtable();

	private Hashtable m_ProviderData = new Hashtable();

	private TypeFilterLevel m_TypeFilterLevel = TypeFilterLevel.Full;

	private IChannelReceiver m_ChannelReceiver = null;

	private IServerChannelSink m_nextSink = null;

	private IChannelDataStore m_ChannelData = null;

	public IServerChannelSinkProvider Next
	{
		get
		{
			return m_nextIServerChannelSink;
		}
		set
		{
			m_nextIServerChannelSink = value;
		}
	}

	public TypeFilterLevel TypeFilterLevel
	{
		get
		{
			return m_TypeFilterLevel;
		}
		set
		{
			m_TypeFilterLevel = value;
		}
	}

	public eLePhantServerSinkProvider()
	{
		//IL_0062: Unknown result type (might be due to invalid IL or missing references)
		//IL_006c: Expected O, but got Unknown
		m_Properties.Add("includeVersions", true);
		m_nextIServerChannelSink = (IServerChannelSinkProvider)new BinaryServerFormatterSinkProvider((IDictionary)m_Properties, (ICollection)m_ProviderData);
	}

	public eLePhantServerSinkProvider(Hashtable Properties, Hashtable ProviderData)
	{
		//IL_0060: Unknown result type (might be due to invalid IL or missing references)
		//IL_006a: Expected O, but got Unknown
		if (Properties != null)
		{
			m_Properties = Properties;
		}
		if (ProviderData != null)
		{
			m_ProviderData = ProviderData;
		}
		m_nextIServerChannelSink = (IServerChannelSinkProvider)new BinaryServerFormatterSinkProvider((IDictionary)m_Properties, (ICollection)m_ProviderData);
	}

	public IServerChannelSink CreateSink(IChannelReceiver channel)
	{
		//IL_001e: Unknown result type (might be due to invalid IL or missing references)
		//IL_0028: Expected O, but got Unknown
		m_ChannelReceiver = channel;
		IServerChannelSink val = null;
		if (m_nextIServerChannelSink == null)
		{
			Next = (IServerChannelSinkProvider)new BinaryServerFormatterSinkProvider((IDictionary)m_Properties, (ICollection)m_ProviderData);
		}
		val = m_nextIServerChannelSink.CreateSink(channel);
		if (m_nextSink == null)
		{
			m_nextSink = (IServerChannelSink)(object)new eLePhantServerChannelSink((IServerChannelSinkProvider)(object)this, channel, val);
			return m_nextSink;
		}
		return (IServerChannelSink)(object)new eLePhantServerChannelSink((IServerChannelSinkProvider)(object)this, channel, val);
	}

	public void GetChannelData(IChannelDataStore channelData)
	{
		m_ChannelData = channelData;
	}

	public IChannelDataStore GetChannelData()
	{
		return m_ChannelData;
	}
}
