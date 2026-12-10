using System;
using System.Collections;
using System.Threading;

namespace eLePhant.eDonkey;

internal class CConnectionsList
{
	private bool m_Closing;

	private ArrayList m_ArrayList;

	private Thread m_ReceiveTh;

	public CConnectionsList()
	{
		m_ArrayList = ArrayList.Synchronized(new ArrayList());
		m_Closing = false;
		if (CKernel.Preferences.GetBool("UseSyncSockets"))
		{
			m_ReceiveTh = new Thread(m_ReceiverThread);
			m_ReceiveTh.Start();
		}
	}

	public int Count()
	{
		return m_ArrayList.Count;
	}

	public void CloseAll()
	{
		m_Closing = true;
		lock (m_ArrayList.SyncRoot)
		{
			foreach (CConnection array in m_ArrayList)
			{
				array.CloseSocket();
			}
		}
		m_ArrayList.Clear();
	}

	public void Add(CConnection cn)
	{
		if (m_Closing)
		{
			cn.CloseSocket();
		}
		else
		{
			m_ArrayList.Add(cn);
		}
	}

	public void Remove(CConnection cn)
	{
		if (m_Closing)
		{
			cn.CloseSocket();
		}
		else
		{
			m_ArrayList.Remove(cn);
		}
	}

	public void CheckTimeOuts()
	{
		TimeSpan timeSpan = new TimeSpan(0, 0, 40);
		TimeSpan timeSpan2 = new TimeSpan(0, 0, 10);
		TimeSpan timeSpan3 = new TimeSpan(0, 0, 12);
		for (int i = 0; i < m_ArrayList.Count; i++)
		{
			CConnection cConnection = (CConnection)m_ArrayList[i];
			if (cConnection.Connected)
			{
				if (DateTime.Now - cConnection.LastPacket >= timeSpan)
				{
					cConnection.OnTimeOut();
				}
				else if (DateTime.Now - cConnection.LastPacket >= timeSpan2 && DateTime.Now - cConnection.LastPacket <= timeSpan3)
				{
					cConnection.OnMiniTimeOut();
				}
			}
		}
	}

	private void m_ReceiverThread()
	{
		while (!m_Closing)
		{
			try
			{
				for (int i = 0; i < m_ArrayList.Count; i++)
				{
					CConnection cConnection = (CConnection)m_ArrayList[i];
					if (cConnection.Connected && cConnection.CheckAndReceive())
					{
						cConnection.CheckAndSend();
					}
				}
			}
			catch
			{
			}
			Thread.Sleep(15);
		}
	}
}
