using System;
using System.Collections;

namespace eLePhant.eDonkey;

internal class CSourcesOld
{
	private ArrayList m_ArrayList;

	private TimeSpan m_diffTime;

	private TimeSpan m_diffCleaningTime;

	private DateTime m_LastCleaned;

	public CSourcesOld()
	{
		m_ArrayList = ArrayList.Synchronized(new ArrayList());
		ref TimeSpan diffTime = ref m_diffTime;
		diffTime = new TimeSpan(0, 50, 0);
		ref TimeSpan diffCleaningTime = ref m_diffCleaningTime;
		diffCleaningTime = new TimeSpan(0, 10, 0);
		m_LastCleaned = DateTime.MinValue;
	}

	public CSourceOld GetSourceOld(byte[] UserHash)
	{
		lock (m_ArrayList.SyncRoot)
		{
			foreach (CSourceOld array in m_ArrayList)
			{
				if (CKernel.SameHash(ref UserHash, ref array.UserHash))
				{
					return array;
				}
			}
		}
		return null;
	}

	public bool AddClient(CClient client)
	{
		if (client.DownFileChunks == null)
		{
			return false;
		}
		CSourceOld sourceOld = GetSourceOld(client.UserHash);
		if (sourceOld == null)
		{
			CSourceOld value = new CSourceOld(client);
			m_ArrayList.Add(value);
			return true;
		}
		sourceOld.DeletedTime = DateTime.Now;
		return false;
	}

	public void CleanOldSources()
	{
		if (DateTime.Now - m_LastCleaned < m_diffCleaningTime)
		{
			return;
		}
		m_LastCleaned = DateTime.Now;
		ArrayList arrayList = null;
		lock (m_ArrayList.SyncRoot)
		{
			foreach (CSourceOld array in m_ArrayList)
			{
				if (DateTime.Now - array.DeletedTime > m_diffTime)
				{
					if (arrayList == null)
					{
						arrayList = new ArrayList();
					}
					arrayList.Add(array);
				}
			}
		}
		if (arrayList == null)
		{
			return;
		}
		foreach (CSourceOld item in arrayList)
		{
			m_ArrayList.Remove(item);
		}
	}
}
