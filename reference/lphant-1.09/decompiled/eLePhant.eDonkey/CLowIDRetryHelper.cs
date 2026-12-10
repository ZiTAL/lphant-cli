namespace eLePhant.eDonkey;

internal class CLowIDRetryHelper
{
	private byte m_numRetriesLowID;

	private ushort m_tcpPort;

	private ushort m_udpPort;

	public CLowIDRetryHelper()
	{
		uint uInt = CKernel.Preferences.GetUInt("ID");
		if (uInt > 16777216)
		{
			m_numRetriesLowID = 3;
			m_tcpPort = (ushort)CKernel.Preferences.GetProperty("TCPPort");
			m_udpPort = (ushort)CKernel.Preferences.GetProperty("UDPPort");
		}
		else
		{
			m_numRetriesLowID = 0;
			m_tcpPort = 0;
			m_tcpPort = 0;
		}
	}

	public bool ShouldRetry()
	{
		bool result = false;
		if (m_numRetriesLowID > 0)
		{
			lock (this)
			{
				if (m_tcpPort != (ushort)CKernel.Preferences.GetProperty("TCPPort") || m_udpPort != (ushort)CKernel.Preferences.GetProperty("UDPPort"))
				{
					m_numRetriesLowID = 0;
					result = false;
				}
				else
				{
					m_numRetriesLowID--;
					result = true;
				}
			}
		}
		return result;
	}

	public void GotHighID()
	{
		lock (this)
		{
			m_numRetriesLowID = 3;
			m_tcpPort = (ushort)CKernel.Preferences.GetProperty("TCPPort");
			m_udpPort = (ushort)CKernel.Preferences.GetProperty("UDPPort");
		}
	}
}
